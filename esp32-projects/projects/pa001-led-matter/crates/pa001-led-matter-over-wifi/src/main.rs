#![no_std]
#![no_main]
#![recursion_limit = "256"]

extern crate alloc;

mod hostname;
#[cfg(feature = "diagnostics")]
mod signal;

use core::pin::pin;

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use esp_alloc::heap_allocator;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::flash::Flash;
use esp_hal::ram;
use esp_hal::rng::{Trng, TrngSource};
use esp_hal::timer::timg::TimerGroup;
use log::{error, info, warn};
use pa001_matter::board::{self, PanelParts};
#[cfg(feature = "diagnostics")]
use pa001_matter::health;
use pa001_matter::identity::{self, WIFI as IDENTITY};
use pa001_matter::light::{self, Light, Scenes};
use pa001_matter::panel::Panel;
use pa001_matter::storage;
#[cfg(feature = "diagnostics")]
use pa001_matter::thermometer::{self, Thermometer};
use rs_matter_embassy::enet::net::StaticPool;
use rs_matter_embassy::matter::crypto::{Crypto, default_crypto};
use rs_matter_embassy::matter::dm::clusters::basic_info::BasicInfoConfig;
use rs_matter_embassy::matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter_embassy::matter::dm::{Async, EmptyHandler, Node};
use rs_matter_embassy::matter::root_endpoint;
use rs_matter_embassy::matter::utils::init::InitMaybeUninit;
use rs_matter_embassy::rand::reseeding_csprng;
use rs_matter_embassy::stack::MatterStack;
use rs_matter_embassy::stack::wireless::BTP_BUMP_SIZE;
use rs_matter_embassy::wireless::esp::EspWifiRadio;
use rs_matter_embassy::wireless::{EmbassyWifi, EmbassyWifiNetwork};
use static_cell::{ConstStaticCell, StaticCell};

use crate::hostname::Hostname;

// Application descriptor required by the ESP-IDF bootloader.
esp_bootloader_esp_idf::esp_app_desc!();

/// Working memory for the Matter stack's tasks. Too little panics at startup.
const TASK_MEMORY: usize = 22_000 + BTP_BUMP_SIZE;

/// For the radio, and briefly for certificates.
const HEAP_SIZE: usize = 100 * 1024;
/// RAM that only the bootloader used.
const RECLAIMED: usize = esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE;

type Stack = MatterStack<'static, TASK_MEMORY, EmbassyWifiNetwork>;

static PANEL: Panel = Panel::new();
static INFO: StaticCell<BasicInfoConfig> = StaticCell::new();
static STACK: StaticCell<Stack> = StaticCell::new();
static SCENES: StaticCell<Scenes> = StaticCell::new();
static PACKETS: ConstStaticCell<StaticPool> = ConstStaticCell::new(StaticPool::new());

const NODE: Node = Node {
    endpoints: &[
        #[cfg(not(feature = "diagnostics"))]
        root_endpoint!(wifi),
        #[cfg(feature = "diagnostics")]
        root_endpoint!(wifi, sw_diag(heap, thread)),
        light::ENDPOINT,
        #[cfg(feature = "diagnostics")]
        thermometer::ENDPOINT,
    ],
};

#[esp_rtos::main]
async fn main(_spawner: Spawner) {
    #[cfg(feature = "diagnostics")]
    health::watch_stack();

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_log::init_usb!(peripherals);
    let info = INFO.init(IDENTITY.info(board::serial_number()));
    info!("Starting {} {}", info.product_name, info.sw_ver_str);

    heap_allocator!(size: HEAP_SIZE - RECLAIMED);
    heap_allocator!(#[ram(reclaimed)] size: RECLAIMED);

    let timers = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timers.timer0);
    board::start_panel(
        &PANEL,
        PanelParts {
            led: peripherals.GPIO8,
            sw1: peripherals.GPIO9,
            rmt: peripherals.RMT,
            rmt_channel: peripherals.RMT_CH0,
            watchdog: timers.wdt,
        },
        peripherals.FROM_CPU_INTR2,
    );

    let stack = STACK.uninit().init_with(MatterStack::init(
        info,
        IDENTITY.pairing().into(),
        IDENTITY.attestation,
    ));

    let _entropy = TrngSource::new(peripherals.RNG, peripherals.ADC1);
    let crypto = default_crypto(
        reseeding_csprng(Trng::try_new().unwrap(), 1000).unwrap(),
        IDENTITY.private_key,
    );
    let mut rand = crypto.weak_rand().unwrap();

    let light = Light::new(&PANEL, SCENES.uninit().init_with(Scenes::init()), &mut rand);
    let root = EmptyHandler.chain(
        |endpoint, _| endpoint == ROOT_ENDPOINT_ID,
        Async(Stack::root_handler(
            stack.matter(),
            &board::MEMORY,
            &mut rand,
        )),
    );
    let handler = light.handler(stack.matter(), &mut rand, root);
    #[cfg(feature = "diagnostics")]
    let thermometer = Thermometer::new(&health::TEMPERATURE, &PANEL, &mut rand);
    #[cfg(feature = "diagnostics")]
    let handler = thermometer.handler(&mut rand, handler);

    let mut flash = Flash::new(peripherals.FLASH, Default::default()).unwrap();
    let mut store = storage::open(&mut flash);
    stack.startup(&crypto, &mut store).await.unwrap();
    stack.matter().set_boot_reason(board::boot_reason());
    info!(
        "Boot reason: {:?}, reboots: {}",
        stack.matter().boot_reason(),
        stack.matter().reboot_count()
    );
    #[cfg(feature = "diagnostics")]
    _spawner.spawn(health::run(stack.matter(), &PANEL, peripherals.TSENS).unwrap());

    {
        let kv = stack.matter().kv(&mut store);
        identity::note_version(stack.matter(), &kv);

        // Bluetooth, for pairing, runs at the same time as Wi-Fi.
        let matter = pin!(stack.run_wifi(
            EmbassyWifi::new(
                EspWifiRadio::new(peripherals.WIFI, peripherals.BT),
                PACKETS.take(),
                rand,
                true, // Use a random Bluetooth address
                stack,
            ),
            &crypto,
            (NODE, &handler),
            &kv,
            Hostname::new(board::hostname()),
        ));

        match select(matter, PANEL.serve(stack.matter(), &crypto, &kv)).await {
            Either::First(result) => {
                error!("Matter stopped: {result:?}");
                esp_hal::system::software_reset();
            }
            Either::Second(()) => warn!("SW1: factory reset"),
        }
    }

    stack.reset(&crypto, (NODE, &handler), store).await.unwrap();
    esp_hal::system::software_reset();
}
