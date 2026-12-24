//! Health information for Home Assistant.

use core::time::Duration;

/// Keeps time although the timer of some v0.2 chips can jump back by minutes or
/// hours.
#[derive(Debug, Default)]
pub struct Clock {
    last: Duration,
    uptime: Duration,
}

impl Clock {
    /// Takes the timer's value and returns the time since the last call, or
    /// `None` if the timer jumped back. Everything else that waits for the timer
    /// then waits for too long, so the program should restart.
    pub fn tick(&mut self, timer: Duration) -> Option<Duration> {
        let elapsed = timer.checked_sub(self.last);
        self.last = timer;
        self.uptime += elapsed.unwrap_or_default();
        elapsed
    }

    /// Time since the start. Never goes back.
    pub fn uptime(&self) -> Duration {
        self.uptime
    }
}

/// Why the chip started. The numbers are Matter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BootReason {
    Unspecified = 0,
    PowerOn = 1,
    BrownOut = 2,
    SoftwareWatchdog = 3,
    HardwareWatchdog = 4,
    Software = 6,
}

impl BootReason {
    /// Takes the ESP32-C6's reset code, from the `RESET_REASON` table of its
    /// technical reference manual.
    pub fn from_reset_code(code: u8) -> Self {
        match code {
            0x01 => Self::PowerOn,
            0x03 | 0x0c => Self::Software,
            // The timer groups' watchdogs, which guard the program.
            0x07 | 0x08 | 0x0b | 0x11 => Self::SoftwareWatchdog,
            // The low-power and super watchdogs, which guard the chip.
            0x09 | 0x0d | 0x10 | 0x12 => Self::HardwareWatchdog,
            0x0f => Self::BrownOut,
            // Includes resets from the USB port, such as after flashing.
            _ => Self::Unspecified,
        }
    }
}

/// Smallest temperature change to report, in 1/100 °C.
const TEMPERATURE_STEP: u16 = 50;

/// Hides small temperature changes, so they don't fill Home Assistant's history.
#[derive(Debug, Default)]
pub struct TemperatureFilter {
    reported: Option<i16>,
}

impl TemperatureFilter {
    /// Takes a measurement in 1/100 °C, or `None` without a valid one. Returns
    /// whether it is worth reporting.
    pub fn update(&mut self, measured: Option<i16>) -> bool {
        let is_new = match (self.reported, measured) {
            (Some(reported), Some(measured)) => measured.abs_diff(reported) >= TEMPERATURE_STEP,
            (reported, measured) => reported != measured,
        };
        if is_new {
            self.reported = measured;
        }
        is_new
    }

    /// What was last worth reporting.
    pub fn last(&self) -> Option<i16> {
        self.reported
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);
    const TICK: Duration = Duration::from_millis(4);

    #[test]
    fn uptime_follows_the_timer() {
        let mut clock = Clock::default();
        for i in 1..=1000 {
            assert_eq!(clock.tick(TICK * i), Some(TICK));
        }
        assert_eq!(clock.uptime(), TICK * 1000);
        assert_eq!(clock.tick(TICK * 1000), Some(Duration::ZERO));
    }

    #[test]
    fn uptime_survives_a_jump_back_and_reports_it_once() {
        let mut clock = Clock::default();
        clock.tick(HOUR * 5);
        assert_eq!(clock.tick(HOUR * 2), None);
        assert_eq!(clock.uptime(), HOUR * 5);

        assert_eq!(clock.tick(HOUR * 2 + TICK), Some(TICK));
        assert_eq!(clock.uptime(), HOUR * 5 + TICK);
    }

    #[test]
    fn boot_reasons_match_the_reset_codes() {
        use BootReason::*;
        for (reason, codes) in [
            (PowerOn, &[0x01][..]),
            (Software, &[0x03, 0x0c]),
            (SoftwareWatchdog, &[0x07, 0x08, 0x0b, 0x11]),
            (HardwareWatchdog, &[0x09, 0x0d, 0x10, 0x12]),
            (BrownOut, &[0x0f]),
            (Unspecified, &[0x00, 0x05, 0x15, 0x16, 0x18, 0xff]),
        ] {
            for &code in codes {
                assert_eq!(BootReason::from_reset_code(code), reason, "{code:#x}");
            }
        }
    }

    #[test]
    fn small_temperature_changes_are_not_reported() {
        let mut filter = TemperatureFilter::default();
        let mut reports = |values: &[i16]| -> Vec<i16> {
            let mut values = values.to_vec();
            values.retain(|&v| filter.update(Some(v)));
            values
        };
        assert_eq!(reports(&[4000, 4049, 3951, 4010]), [4000]);
        // Slow changes add up, as they are compared with the last report.
        assert_eq!(reports(&[4020, 4040, 4050, 4070, 4099, 4100]), [4050, 4100]);
        assert_eq!(reports(&[4051, 4050]), [4050]);
        // From one end of the range to the other.
        assert_eq!(reports(&[i16::MIN, i16::MAX]), [i16::MIN, i16::MAX]);
    }

    #[test]
    fn the_last_report_stays_until_the_next_one() {
        let mut filter = TemperatureFilter::default();
        assert_eq!(filter.last(), None);
        for (measured, last) in [(4000, 4000), (4049, 4000), (4050, 4050), (4001, 4050)] {
            filter.update(Some(measured));
            assert_eq!(filter.last(), Some(last), "{measured}");
        }
    }

    #[test]
    fn losing_and_regaining_the_temperature_is_reported_once() {
        let mut filter = TemperatureFilter::default();
        assert!(!filter.update(None));
        for (measured, is_new) in [
            (Some(4000), true),
            (None, true),
            (None, false),
            // The same as before, but it wasn't known in between.
            (Some(4000), true),
        ] {
            assert_eq!(filter.update(measured), is_new, "{measured:?}");
            assert_eq!(filter.last(), measured);
        }
    }
}
