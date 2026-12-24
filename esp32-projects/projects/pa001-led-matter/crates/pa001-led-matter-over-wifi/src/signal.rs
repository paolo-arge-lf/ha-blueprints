//! Writes the strength of the Wi-Fi signal to the log.

use embassy_time::Timer;
use log::info;
use pa001_matter::health::LOG_INTERVAL;
use rs_matter_embassy::matter::dm::clusters::gen_diag::NetifDiag;

unsafe extern "C" {
    // Part of the Wi-Fi driver. `esp-radio` only offers it to the owner of its
    // controller, which is the Matter stack.
    fn esp_wifi_sta_get_rssi(rssi: *mut i32) -> i32;
}

/// Never returns.
pub async fn log(netif: impl NetifDiag) {
    loop {
        Timer::after(LOG_INTERVAL).await;
        let mut connected = false;
        let found = netif.netifs(&mut |netif| {
            connected |= netif.operational;
            Ok(())
        });
        if found.is_err() || !connected {
            continue;
        }
        let mut rssi = 0;
        // SAFETY: the driver is running, because the board is connected. It only
        // writes one number, and fails if the connection was lost just now.
        if unsafe { esp_wifi_sta_get_rssi(&mut rssi) } == 0 {
            info!("Wi-Fi signal: {rssi} dBm");
        }
    }
}
