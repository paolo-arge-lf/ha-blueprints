//! What pressing SW1 means.

use core::time::Duration;

/// How long the button must stay the same for a change to count.
const DEBOUNCE: Duration = Duration::from_millis(20);
/// A press shorter than this is a short one.
const SHORT: Duration = Duration::from_millis(800);
/// How long to wait after a short press for a second one.
const SECOND_PRESS: Duration = Duration::from_millis(350);
const HOLD_TO_PAIR: Duration = Duration::from_secs(5);
const HOLD_TO_RESET: Duration = Duration::from_secs(10);

/// The most time that one sample can add. A stalled program or a fault in the
/// chip's timer must not turn a short press into a factory reset.
const MAX_STEP: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Short press.
    Toggle,
    /// Double press.
    NextColor,
    /// Released after 5 to 10 seconds.
    OpenPairing,
    /// Released after 10 seconds or more.
    FactoryReset,
}

/// What a long press will do once the button is released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    OpenPairing,
    FactoryReset,
}

impl Hold {
    fn after(held: Duration) -> Option<Self> {
        if held >= HOLD_TO_RESET {
            Some(Self::FactoryReset)
        } else if held >= HOLD_TO_PAIR {
            Some(Self::OpenPairing)
        } else {
            None
        }
    }
}

impl From<Hold> for Action {
    fn from(hold: Hold) -> Self {
        match hold {
            Hold::OpenPairing => Self::OpenPairing,
            Hold::FactoryReset => Self::FactoryReset,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum State {
    /// Pressed since before the start, so nobody knows for how long.
    Ignored,
    Idle,
    Pressed {
        held: Duration,
        second: bool,
    },
    /// Released after one short press.
    Waiting {
        waited: Duration,
    },
}

#[derive(Debug)]
pub struct Button {
    down: bool,
    /// How long the samples have differed from `down`.
    differing: Option<Duration>,
    state: State,
}

impl Button {
    /// `down` is whether the button is pressed now. That press does nothing.
    pub fn new(down: bool) -> Self {
        Self {
            down,
            differing: None,
            state: if down { State::Ignored } else { State::Idle },
        }
    }

    /// Takes one sample, `elapsed` after the previous one. Every action happens
    /// after a release, never during a press.
    pub fn update(&mut self, down: bool, elapsed: Duration) -> Option<Action> {
        let elapsed = elapsed.min(MAX_STEP);
        self.debounce(down, elapsed);

        let mut action = None;
        self.state = match (self.state, self.down) {
            (State::Ignored, true) => State::Ignored,
            (State::Ignored | State::Idle, false) => State::Idle,
            (State::Idle, true) => State::Pressed {
                held: Duration::ZERO,
                second: false,
            },
            (State::Pressed { held, second }, true) => State::Pressed {
                held: held + elapsed,
                second,
            },
            (State::Pressed { held, second }, false) => {
                action = Hold::after(held).map(Action::from);
                match (held < SHORT, second) {
                    (true, false) => State::Waiting {
                        waited: Duration::ZERO,
                    },
                    (true, true) => {
                        action = Some(Action::NextColor);
                        State::Idle
                    }
                    (false, _) => State::Idle,
                }
            }
            (State::Waiting { .. }, true) => State::Pressed {
                held: Duration::ZERO,
                second: true,
            },
            (State::Waiting { waited }, false) if waited + elapsed < SECOND_PRESS => {
                State::Waiting {
                    waited: waited + elapsed,
                }
            }
            (State::Waiting { .. }, false) => {
                action = Some(Action::Toggle);
                State::Idle
            }
        };
        action
    }

    /// What releasing the button now would do, once it has been held for long
    /// enough. The LED shows this.
    pub fn holding(&self) -> Option<Hold> {
        match self.state {
            State::Pressed { held, .. } => Hold::after(held),
            _ => None,
        }
    }

    fn debounce(&mut self, down: bool, elapsed: Duration) {
        if down == self.down {
            self.differing = None;
            return;
        }
        let differing = self.differing.map_or(Duration::ZERO, |time| time + elapsed);
        if differing < DEBOUNCE {
            self.differing = Some(differing);
        } else {
            self.differing = None;
            self.down = down;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Action::*;
    use super::*;

    const SAMPLE_MS: u64 = 4;

    /// Presses and releases the button for the given milliseconds in turn,
    /// starting with a press, then leaves it alone for a second. Returns each
    /// action and when it happened.
    fn timeline(presses_and_gaps: &[u64]) -> Vec<(u64, Action)> {
        let mut button = Button::new(false);
        let mut now = 0;
        let mut actions = vec![];
        let steps = presses_and_gaps.iter().chain([&1000]);
        for (i, &duration) in steps.enumerate() {
            let last = i == presses_and_gaps.len();
            for _ in 0..duration / SAMPLE_MS {
                now += SAMPLE_MS;
                let down = i % 2 == 0 && !last;
                if let Some(action) = button.update(down, Duration::from_millis(SAMPLE_MS)) {
                    actions.push((now, action));
                }
            }
        }
        actions
    }

    fn actions(presses_and_gaps: &[u64]) -> Vec<Action> {
        timeline(presses_and_gaps).iter().map(|&(_, a)| a).collect()
    }

    #[test]
    fn a_short_press_toggles_once_a_second_press_is_ruled_out() {
        for press in [40, 200, 780] {
            let result = timeline(&[press]);
            let [(time, Toggle)] = result[..] else {
                panic!("{press} ms: {result:?}");
            };
            let wait = time - press;
            assert!((350..400).contains(&wait), "{press} ms: waited {wait} ms");
        }
    }

    #[test]
    fn two_short_presses_change_the_color_without_toggling() {
        assert_eq!(actions(&[100, 40, 100]), [NextColor]);
        assert_eq!(actions(&[100, 340, 100]), [NextColor]);
        assert_eq!(actions(&[700, 340, 700]), [NextColor]);
    }

    #[test]
    fn presses_further_apart_toggle_twice() {
        assert_eq!(actions(&[100, 372, 100]), [Toggle, Toggle]);
    }

    #[test]
    fn further_presses_start_again() {
        assert_eq!(actions(&[100, 100, 100, 100, 100]), [NextColor, Toggle]);
        assert_eq!(
            actions(&[100, 100, 100, 100, 100, 100, 100]),
            [NextColor, NextColor]
        );
    }

    #[test]
    fn releases_between_short_and_long_do_nothing() {
        for press in [820, 2000, 4980] {
            assert_eq!(actions(&[press]), [], "{press} ms");
            assert_eq!(actions(&[100, 100, press]), [], "second, {press} ms");
        }
    }

    #[test]
    fn long_holds_act_once_on_release_and_never_toggle() {
        for (press, expected) in [
            (5020, OpenPairing),
            (9980, OpenPairing),
            (10_020, FactoryReset),
            (60_000, FactoryReset),
        ] {
            let result = timeline(&[press]);
            let [(time, action)] = result[..] else {
                panic!("{press} ms: {result:?}");
            };
            assert_eq!(action, expected, "{press} ms");
            assert!(time >= press, "{press} ms: acted before the release");
        }
    }

    #[test]
    fn a_hold_shows_what_its_release_will_do() {
        let mut button = Button::new(false);
        let mut shown = vec![(0, None)];
        let mut now = 0;
        while now < 11_000 {
            now += SAMPLE_MS;
            assert_eq!(button.update(true, Duration::from_millis(SAMPLE_MS)), None);
            if button.holding() != shown.last().unwrap().1 {
                shown.push((now, button.holding()));
            }
        }
        let [
            (_, None),
            (pair, Some(Hold::OpenPairing)),
            (reset, Some(Hold::FactoryReset)),
        ] = shown[..]
        else {
            panic!("{shown:?}");
        };
        assert!((5000..5050).contains(&pair), "{pair}");
        assert!((10_000..10_050).contains(&reset), "{reset}");
    }

    #[test]
    fn ignores_bounce_and_glitches() {
        // Glitches shorter than the debounce time, however many there are.
        assert_eq!(actions(&[8, 8, 16, 8, 16, 40, 16]), []);
        // One press that bounces at both ends.
        assert_eq!(actions(&[8, 4, 12, 4, 200, 8, 12, 4, 8]), [Toggle]);
        // Losing contact for a moment doesn't end a hold.
        assert_eq!(actions(&[3000, 12, 3000]), [OpenPairing]);
    }

    #[test]
    fn a_press_from_before_the_start_does_nothing() {
        let sample = Duration::from_millis(SAMPLE_MS);
        for held in [0, 40, 500, 6000, 11_000] {
            let mut button = Button::new(true);
            for i in 0..(held + 1000) / SAMPLE_MS {
                let down = i < held / SAMPLE_MS;
                assert_eq!(button.update(down, sample), None, "{held} ms");
                assert_eq!(button.holding(), None, "{held} ms");
            }

            // The next press counts.
            let actions: Vec<_> = (0..200)
                .filter_map(|i| button.update(i < 25, sample))
                .collect();
            assert_eq!(actions, [Toggle], "{held} ms");
        }
    }

    #[test]
    fn a_time_jump_cannot_turn_a_press_into_a_hold() {
        let mut button = Button::new(false);
        let sample = Duration::from_millis(SAMPLE_MS);
        for _ in 0..25 {
            button.update(true, sample);
        }
        button.update(true, Duration::from_secs(3600));
        assert_eq!(button.holding(), None);

        let actions: Vec<_> = (0..200)
            .filter_map(|_| button.update(false, sample))
            .collect();
        assert_eq!(actions, [Toggle]);
    }
}
