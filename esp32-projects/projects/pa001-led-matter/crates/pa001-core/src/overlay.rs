//! What the LED shows instead of the light, to tell the user something.

use core::time::Duration;

use crate::color::{Color, Light, PRESETS};
use crate::gesture::Hold;

const RED: Color = PRESETS[0];
const WHITE: Color = PRESETS[3];
const CYAN: Color = Color::HueSaturation {
    hue: 0x8000,
    saturation: 254,
};

/// Everything the LED may have to signal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Signals {
    /// What releasing SW1 now would do, from [`Button::holding`].
    ///
    /// [`Button::holding`]: crate::gesture::Button::holding
    pub holding: Option<Hold>,
    /// A controller asked the light to identify itself.
    pub identifying: bool,
    /// Another controller can pair now.
    pub pairing_open: bool,
}

impl Signals {
    /// What to show at `time`: the most urgent signal, or `light` if there is
    /// none. `light` itself never changes, so it is back once signals end.
    pub fn apply(self, light: Light, time: Duration) -> Light {
        // Every signal repeats within four seconds.
        let time_ms = (time.as_secs() % 4) as u32 * 1000 + time.subsec_millis();
        match self.holding {
            Some(Hold::FactoryReset) => blink(RED, 250, time_ms),
            Some(Hold::OpenPairing) => pulse(CYAN, 254, 2000, time_ms),
            None if self.identifying => blink(WHITE, 1000, time_ms),
            None if self.pairing_open => pulse(CYAN, 120, 4000, time_ms),
            None => light,
        }
    }
}

/// On for the first half of each period.
fn blink(color: Color, period_ms: u32, time_ms: u32) -> Light {
    Light {
        on: time_ms % period_ms < period_ms / 2,
        level: 254,
        color,
    }
}

/// Rises to `peak` and falls again once in each period.
fn pulse(color: Color, peak: u8, period_ms: u32, time_ms: u32) -> Light {
    let half = period_ms / 2;
    let from_peak = (time_ms % period_ms).abs_diff(half);
    let level = u32::from(peak) * (half - from_peak) / half;
    Light {
        on: true,
        level: (level as u8).max(1),
        color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: Light = Light {
        on: true,
        level: 100,
        color: Color::Xy { x: 20000, y: 20000 },
    };

    /// What the LED shows over eight seconds, every 10 ms.
    fn show(signals: Signals, light: Light) -> Vec<Light> {
        (0..800)
            .map(|i| signals.apply(light, Duration::from_millis(i * 10)))
            .collect()
    }

    fn all_signals() -> Vec<Signals> {
        let mut all = vec![];
        for holding in [None, Some(Hold::OpenPairing), Some(Hold::FactoryReset)] {
            for identifying in [false, true] {
                for pairing_open in [false, true] {
                    all.push(Signals {
                        holding,
                        identifying,
                        pairing_open,
                    });
                }
            }
        }
        all
    }

    /// How often the LED goes from off to on in eight seconds.
    fn blinks(shown: &[Light]) -> usize {
        shown.windows(2).filter(|w| !w[0].on && w[1].on).count()
    }

    #[test]
    fn the_most_urgent_signal_wins() {
        let reset = Signals {
            holding: Some(Hold::FactoryReset),
            ..Default::default()
        };
        let pair = Signals {
            holding: Some(Hold::OpenPairing),
            ..Default::default()
        };
        let identify = Signals {
            identifying: true,
            ..Default::default()
        };
        let open = Signals {
            pairing_open: true,
            ..Default::default()
        };

        for signals in all_signals() {
            let expected = match signals {
                s if s.holding == reset.holding => reset,
                s if s.holding == pair.holding => pair,
                s if s.identifying => identify,
                s if s.pairing_open => open,
                _ => Signals::default(),
            };
            assert_eq!(show(signals, LIGHT), show(expected, LIGHT), "{signals:?}");
        }

        // And each of them looks different.
        let looks = [reset, pair, identify, open, Signals::default()].map(|s| show(s, LIGHT));
        for (i, look) in looks.iter().enumerate() {
            assert!(!looks[..i].contains(look), "{i}");
        }
    }

    #[test]
    fn signals_look_the_same_whatever_the_light_does() {
        let off = Light { on: false, ..LIGHT };
        for signals in all_signals() {
            if signals == Signals::default() {
                assert_eq!(show(signals, off), [off; 800]);
            } else {
                assert_eq!(show(signals, off), show(signals, LIGHT), "{signals:?}");
            }
        }
    }

    #[test]
    fn signals_stay_smooth_however_long_the_light_runs() {
        for signals in all_signals() {
            for cycles in [1, 1000, 1_000_000_000] {
                let start = Duration::from_secs(4 * cycles);
                for time in (0..4000).map(Duration::from_millis) {
                    assert_eq!(
                        signals.apply(LIGHT, start + time),
                        signals.apply(LIGHT, time)
                    );
                }
            }
        }
    }

    #[test]
    fn the_reset_warning_is_a_fast_red_blink() {
        let shown = show(
            Signals {
                holding: Some(Hold::FactoryReset),
                ..Default::default()
            },
            LIGHT,
        );
        assert!(shown.iter().all(|light| light.color == RED));
        assert!((31..=32).contains(&blinks(&shown)), "4 per second");
    }

    #[test]
    fn pairing_signals_are_smooth_cyan_pulses() {
        let hold = Signals {
            holding: Some(Hold::OpenPairing),
            ..Default::default()
        };
        let open = Signals {
            pairing_open: true,
            ..Default::default()
        };
        for (signals, pulses, peak) in [(hold, 4, 254), (open, 2, 120)] {
            let shown = show(signals, LIGHT);
            assert!(shown.iter().all(|light| light.on && light.color == CYAN));
            let levels: Vec<_> = shown.iter().map(|light| light.level).collect();
            assert_eq!(levels.iter().max(), Some(&peak));
            assert_eq!(levels.iter().min(), Some(&1));
            assert_eq!(levels.iter().filter(|&&l| l == peak).count(), pulses);
            assert!(levels.windows(2).all(|w| w[0].abs_diff(w[1]) <= 3));
        }
    }
}
