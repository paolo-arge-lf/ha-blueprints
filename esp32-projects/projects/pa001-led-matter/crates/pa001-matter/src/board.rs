//! The parts of the ESP32-C6-DevKitC-1 that both firmwares use.

use core::time::Duration;

use embassy_sync::once_lock::OnceLock;
use embassy_time::Timer;
use esp_hal::gpio::{Input, InputConfig, Level, Pull};
use esp_hal::interrupt::Priority;
use esp_hal::peripherals::{FROM_CPU_INTR2, GPIO8, GPIO9, RMT, RMT_CH0, TIMG0};
use esp_hal::rmt::{PulseCode, Rmt, RmtConfig, TxConfig};
use esp_hal::time::{Instant, Rate};
use esp_hal::timer::timg::{MwdtStage, MwdtStageAction, Wdt};
use esp_hal::{efuse, system};
use esp_rtos::embassy::InterruptExecutor;
use pa001_core::color::Rgb;
use pa001_core::diag::{BootReason, Clock};
use rs_matter_embassy::sw_diag::EmbassySwDiag;
use rs_matter_embassy::sw_diag::esp::{EspHeap, MAIN_STACK};
use static_cell::StaticCell;

use crate::identity;
use crate::panel::{Controls, Panel};

/// Time between LED updates. Four of them make one dithering cycle.
const FRAME: embassy_time::Duration = embassy_time::Duration::from_millis(4);

/// Restarts the chip if Matter or the LED stop for this long. The timer of some
/// v0.2 chips can jump back by hours, and everything that waits for it would
/// then wait for that long. The watchdog has its own timer.
const WATCHDOG: esp_hal::time::Duration = esp_hal::time::Duration::from_secs(20);

// WS2812 bit timing in RMT ticks of 50 ns: a bit is a high pulse then a low
// one, 1.25 us in all. A longer high pulse means 1.
const TICK_RATE: Rate = Rate::from_mhz(20);
const ZERO: PulseCode = PulseCode::new(Level::High, 8, Level::Low, 17);
const ONE: PulseCode = PulseCode::new(Level::High, 16, Level::Low, 9);

/// The memory use, for Matter.
pub static MEMORY: EmbassySwDiag<EspHeap> = EmbassySwDiag::new(EspHeap, &[&MAIN_STACK]);

/// Everything that the LED, SW1 and the watchdog use.
pub struct PanelParts {
    pub led: GPIO8<'static>,
    pub sw1: GPIO9<'static>,
    pub rmt: RMT<'static>,
    pub rmt_channel: RMT_CH0<'static>,
    pub watchdog: Wdt<TIMG0<'static>>,
}

/// Runs the LED and SW1 from now on, in an interrupt.
pub fn start_panel(panel: &'static Panel, parts: PanelParts, interrupt: FROM_CPU_INTR2<'static>) {
    static EXECUTOR: StaticCell<InterruptExecutor<2>> = StaticCell::new();
    EXECUTOR
        .init(InterruptExecutor::new(interrupt))
        .start(Priority::Priority1)
        .spawn(run_panel(panel, parts).unwrap());
}

#[embassy_executor::task]
async fn run_panel(panel: &'static Panel, parts: PanelParts) {
    let rmt = Rmt::new(parts.rmt, RmtConfig::default())
        .unwrap()
        .into_async();
    let config = TxConfig::default().with_tick_rate(TICK_RATE);
    let mut led = rmt
        .async_tx_channel(parts.rmt_channel, config)
        .unwrap()
        .with_pin(parts.led);
    // SW1 (BOOT) connects GPIO9 to ground when pressed.
    let sw1 = Input::new(parts.sw1, InputConfig::default().with_pull(Pull::Up));

    let mut watchdog = parts.watchdog;
    watchdog.set_stage_action(MwdtStage::Stage0, MwdtStageAction::ResetSystem);
    watchdog.set_timeout(MwdtStage::Stage0, WATCHDOG);
    watchdog.enable();
    watchdog.feed();

    let mut clock = Clock::default();
    let mut controls = Controls::new(panel, sw1.is_low());
    loop {
        let now = Duration::from_micros(Instant::now().duration_since_epoch().as_micros());
        let Some(elapsed) = clock.tick(now) else {
            system::software_reset();
        };
        let color = controls.step(sw1.is_low(), elapsed, clock.uptime());
        // A failed update is replaced by the next one. Waiting for the LED lets
        // the radio's interrupts run, which have the same priority.
        if led.transmit_async(&encode(color)).await.is_err() {
            panel.count_led_error();
        }

        if panel.take_alive() {
            watchdog.feed();
        }
        Timer::after(FRAME).await;
    }
}

/// The LED takes green, red, blue, with the highest bit first.
fn encode(color: Rgb) -> [PulseCode; 24] {
    let bits = u32::from_be_bytes([0, color.g, color.r, color.b]);
    core::array::from_fn(|i| if bits >> (23 - i) & 1 == 1 { ONE } else { ZERO })
}

/// Why the chip started, for Matter.
pub fn boot_reason() -> rs_matter::BootReason {
    use rs_matter::BootReason as Matter;

    let code = system::reset_reason().map_or(0, |reason| reason as u8);
    match BootReason::from_reset_code(code) {
        BootReason::Unspecified => Matter::Unspecified,
        BootReason::PowerOn => Matter::PowerOnReboot,
        BootReason::BrownOut => Matter::BrownOutReset,
        BootReason::SoftwareWatchdog => Matter::SoftwareWatchdogReset,
        BootReason::HardwareWatchdog => Matter::HardwareWatchdogReset,
        BootReason::Software => Matter::SoftwareReset,
    }
}

/// The chip's MAC address in hex.
pub fn serial_number() -> &'static str {
    static TEXT: OnceLock<[u8; 12]> = OnceLock::new();
    str::from_utf8(TEXT.get_or_init(|| identity::serial_number(mac()))).unwrap()
}

/// The board's name on the network.
pub fn hostname() -> &'static str {
    static TEXT: OnceLock<[u8; 12]> = OnceLock::new();
    str::from_utf8(TEXT.get_or_init(|| identity::hostname(mac()))).unwrap()
}

fn mac() -> [u8; 6] {
    efuse::base_mac_address().as_bytes().try_into().unwrap()
}
