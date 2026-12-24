//! The Matter side of the light, shared by the Wi-Fi and Thread firmwares.
#![cfg_attr(not(test), no_std)]
#![recursion_limit = "256"]

#[cfg(target_os = "none")]
pub mod board;
#[cfg(all(feature = "diagnostics", target_os = "none"))]
pub mod health;
pub mod identity;
pub mod light;
pub mod panel;
#[cfg(target_os = "none")]
pub mod storage;
#[cfg(feature = "diagnostics")]
pub mod thermometer;
