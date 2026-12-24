//! Measures the chip's temperature and writes the board's health to the log.

use core::sync::atomic::{AtomicU32, Ordering};

use embassy_time::{Duration, Instant, Timer};
use esp_hal::peripherals::TSENS;
use esp_hal::tsens::{Config, TemperatureSensor};
use log::info;
use rs_matter::Matter;
use rs_matter::persist::{KvBlobStore, PersistError};
use rs_matter_embassy::sw_diag::Heap;
use rs_matter_embassy::sw_diag::esp::{EspHeap, MAIN_STACK};

use crate::panel::Panel;
use crate::thermometer::Measurement;

const MEASURE_INTERVAL: Duration = Duration::from_secs(30);
/// How often to write to the log. The firmwares also use this for their network.
pub const LOG_INTERVAL: Duration = Duration::from_secs(60);

pub static TEMPERATURE: Measurement = Measurement::new();

/// Call this first thing in `main`. The log then tells how much of the stack was
/// never used.
pub fn watch_stack() {
    MAIN_STACK.paint();
}

/// The radio uses this sensor too, but leaves its range alone. While the radio is
/// off, the sensor repeats its last value.
#[embassy_executor::task]
pub async fn run(matter: &'static Matter<'static>, panel: &'static Panel, tsens: TSENS<'static>) {
    let mut sensor = TemperatureSensor::new(tsens, Config::default()).unwrap();
    let mut next_log = Instant::now();
    loop {
        // `None` if the chip has no calibration. It would be 10 °C or more off.
        let celsius = sensor.get_temperature().to_celsius();
        if let Some(celsius) = celsius {
            TEMPERATURE.signal((celsius * 100.0) as i16);
        }

        if Instant::now() >= next_log {
            next_log += LOG_INTERVAL;
            info!(
                "Health: up {} s, boot {:?}, {} reboots, {:.1} C, \
                 heap {} used {} free {} peak, stack {} of {} never used, \
                 {} flash writes, {} LED errors",
                Instant::now().as_secs(),
                matter.boot_reason(),
                matter.reboot_count(),
                celsius.unwrap_or(f32::NAN),
                EspHeap.used(),
                EspHeap.free(),
                EspHeap.used_max().unwrap_or(0),
                MAIN_STACK.free_minimum().unwrap_or(0),
                MAIN_STACK.size(),
                FLASH_WRITES.load(Ordering::Relaxed),
                panel.led_errors(),
            );
        }
        Timer::after(MEASURE_INTERVAL).await;
    }
}

static FLASH_WRITES: AtomicU32 = AtomicU32::new(0);

/// Counts the changes to a store, because each one wears out the flash a little.
pub struct CountWrites<S>(pub S);

impl<S: KvBlobStore> KvBlobStore for CountWrites<S> {
    fn load<'a>(&mut self, key: u16, buf: &'a mut [u8]) -> Result<Option<&'a [u8]>, PersistError> {
        self.0.load(key, buf)
    }

    fn store(&mut self, key: u16, data: &[u8], buf: &mut [u8]) -> Result<(), PersistError> {
        FLASH_WRITES.fetch_add(1, Ordering::Relaxed);
        self.0.store(key, data, buf)
    }

    fn remove(&mut self, key: u16, buf: &mut [u8]) -> Result<(), PersistError> {
        // Not counted, because most of these are for keys that were never saved.
        self.0.remove(key, buf)
    }
}
