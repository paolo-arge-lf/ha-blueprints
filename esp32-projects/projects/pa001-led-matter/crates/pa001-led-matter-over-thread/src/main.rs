#![no_std]
#![no_main]
#![recursion_limit = "256"]

extern crate alloc;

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
use pa001_matter::identity::THREAD as IDENTITY;
use pa001_matter::light::{self, Light, Scenes};
use pa001_matter::panel::Panel;
use pa001_matter::storage;
use rs_matter_embassy::matter::crypto::{Crypto, default_crypto};
use rs_matter_embassy::matter::dm::clusters::basic_info::BasicInfoConfig;
use rs_matter_embassy::matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter_embassy::matter::dm::{Async, EmptyHandler, Node};
use rs_matter_embassy::matter::root_endpoint;
use rs_matter_embassy::matter::utils::init::InitMaybeUninit;
use rs_matter_embassy::ot;
use rs_matter_embassy::rand::reseeding_csprng;
use rs_matter_embassy::stack::MatterStack;
use rs_matter_embassy::stack::wireless::BTP_BUMP_SIZE;
use rs_matter_embassy::wireless::esp::EspThreadRadio;
use rs_matter_embassy::wireless::{EmbassyThread, EmbassyThreadNetwork};
use static_cell::StaticCell;
use tinyrlibc as _;

// Application descriptor required by the ESP-IDF bootloader.
esp_bootloader_esp_idf::esp_app_desc!();

/// Working memory for the Matter stack's tasks. Too little panics at startup.
const TASK_MEMORY: usize = 25_000 + BTP_BUMP_SIZE;

/// For the radio, and briefly for certificates.
const HEAP_SIZE: usize = 100 * 1024;
/// RAM that only the bootloader used.
const RECLAIMED: usize = esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE;

type Stack = MatterStack<'static, TASK_MEMORY, EmbassyThreadNetwork>;

static PANEL: Panel = Panel::new();
static INFO: StaticCell<BasicInfoConfig> = StaticCell::new();
static STACK: StaticCell<Stack> = StaticCell::new();
static SCENES: StaticCell<Scenes> = StaticCell::new();

const NODE: Node = Node {
    endpoints: &[
        root_endpoint!(thread, thread_diag(mle_counts, mac_counts)),
        light::ENDPOINT,
    ],
};

/// The radio's 64-bit address: the chip's MAC address with FF:FE in the middle.
/// `EspThreadRadio::ieee_eui64` puts FE:FF there, unlike ESP-IDF.
fn eui64() -> [u8; 8] {
    let mac = esp_hal::efuse::base_mac_address();
    let mac = mac.as_bytes();
    [mac[0], mac[1], mac[2], 0xff, 0xfe, mac[3], mac[4], mac[5]]
}

#[esp_rtos::main]
async fn main(_spawner: Spawner) {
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
        Async(Stack::root_handler(stack.matter(), &(), &mut rand)),
    );
    let handler = light.handler(stack.matter(), &mut rand, root);

    let mut flash = Flash::new(peripherals.FLASH, Default::default()).unwrap();
    let mut store = storage::open(&mut flash);
    stack.startup(&crypto, &mut store).await.unwrap();
    stack.matter().set_boot_reason(board::boot_reason());
    info!(
        "Boot reason: {:?}, reboots: {}",
        stack.matter().boot_reason(),
        stack.matter().reboot_count()
    );

    {
        let kv = stack.matter().kv(&mut store);

        // Bluetooth, for pairing, stops before Thread starts.
        let matter = pin!(stack.run_thread_no_coex(
            EmbassyThread::new(
                EspThreadRadio::new(peripherals.IEEE802154, peripherals.BT),
                crypto.rand().unwrap(),
                eui64(),
                &kv,
                stack,
                true, // Use a random Bluetooth address
            ),
            &crypto,
            (NODE, &handler),
            &kv,
            (),
        ));

        match select(matter, PANEL.serve(stack.matter(), &crypto, &kv)).await {
            Either::First(result) => {
                error!("Matter stopped: {result:?}");
                esp_hal::system::software_reset();
            }
            Either::Second(()) => warn!("SW1: factory reset"),
        }
    }

    // The Matter stack doesn't know about these. Without this, the old Thread
    // network would stay saved.
    ot::reset_settings(stack.matter().kv(&mut store)).unwrap();
    stack.reset(&crypto, (NODE, &handler), store).await.unwrap();
    esp_hal::system::software_reset();
}
