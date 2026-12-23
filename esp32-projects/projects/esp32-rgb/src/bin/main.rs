#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    gpio::{Input, InputConfig, Level, Pull},
    main,
    rmt::{PulseCode, Rmt, RmtConfig, TxConfig},
    time::{Instant, Rate},
};
use esp32_rgb::{
    button::Button,
    color::{Rgb, wheel},
    cycle::{ColorCycle, Speed},
};
use log::info;

// Application descriptor required by the ESP-IDF bootloader.
esp_bootloader_esp_idf::esp_app_desc!();

const FRAME_MS: u32 = 4;

// WS2812 bit timing in RMT ticks of 50 ns: a bit is a high pulse then a low
// one, 1.25 us in all. A longer high pulse means 1.
const TICK_RATE: Rate = Rate::from_mhz(20);
const ZERO: PulseCode = PulseCode::new(Level::High, 8, Level::Low, 17);
const ONE: PulseCode = PulseCode::new(Level::High, 16, Level::Low, 9);

/// The LED takes green, red, blue, with the highest bit first.
fn encode(color: Rgb) -> [PulseCode; 24] {
    let bits = u32::from_be_bytes([0, color.g, color.r, color.b]);
    core::array::from_fn(|i| if bits >> (23 - i) & 1 == 1 { ONE } else { ZERO })
}

#[main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_log::init_usb!(peripherals);

    // SW1 (BOOT) connects GPIO9 to ground when pressed.
    let sw1 = Input::new(
        peripherals.GPIO9,
        InputConfig::default().with_pull(Pull::Up),
    );

    let rmt = Rmt::new(peripherals.RMT, RmtConfig::default()).unwrap();
    let mut led = rmt
        .tx_channel(
            peripherals.RMT_CH0,
            TxConfig::default().with_tick_rate(TICK_RATE),
        )
        .unwrap()
        .with_pin(peripherals.GPIO8);

    let delay = Delay::new();
    let mut button = Button::default();
    let mut cycle = ColorCycle::new(Speed::Fast);
    info!("Started: {} s per turn", cycle.speed().seconds_per_turn());

    let mut last = Instant::now();
    let mut turn_started = last;
    let mut frame = 0u32;
    loop {
        let now = Instant::now();
        // Saturating, because the timer of some v0.2 chips can jump backward.
        let elapsed_us = now.saturating_sub(last).as_micros() as u32;
        last = now;

        if button.update(sw1.is_low()) {
            cycle.toggle_speed();
            info!("SW1: {} s per turn", cycle.speed().seconds_per_turn());
        }
        if cycle.advance(elapsed_us) {
            info!(
                "Turn completed in {} ms",
                now.saturating_sub(turn_started).as_millis()
            );
            turn_started = now;
        }

        // A failed frame is replaced by the next one 4 ms later.
        let _ = led.transmit(&encode(wheel(cycle.phase(), frame)));
        frame = frame.wrapping_add(1);

        // Also gives the LED the pause it needs to show the new color.
        delay.delay_millis(FRAME_MS);
    }
}
