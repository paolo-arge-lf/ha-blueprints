//! Writes the strength of the Wi-Fi signal to the log.

use embassy_time::Timer;
use log::info;
use pa001_matter::health::LOG_INTERVAL;

unsafe extern "C" {
    // Part of the Wi-Fi driver. `esp-radio` only offers it to the owner of its
    // controller, which is the Matter stack.
    fn esp_wifi_sta_get_rssi(rssi: *mut i32) -> i32;
}

/// Never returns.
pub async fn log() {
    loop {
        let mut rssi = 0;
        // SAFETY: the driver only writes one number, and fails while disconnected.
        if unsafe { esp_wifi_sta_get_rssi(&mut rssi) } == 0 {
            info!("Wi-Fi signal: {rssi} dBm");
        }
        Timer::after(LOG_INTERVAL).await;
    }
}
