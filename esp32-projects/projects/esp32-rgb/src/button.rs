//! Button debouncing.

/// Equal samples in a row needed to accept a change: 20 ms at one per 4 ms.
const STABLE_SAMPLES: u8 = 5;

#[derive(Default)]
pub struct Button {
    pressed: bool,
    differing: u8,
}

impl Button {
    /// Takes one sample. Returns `true` once for each press, not for releases.
    pub fn update(&mut self, down: bool) -> bool {
        if down == self.pressed {
            self.differing = 0;
            return false;
        }
        self.differing += 1;
        if self.differing < STABLE_SAMPLES {
            return false;
        }
        self.differing = 0;
        self.pressed = down;
        down
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presses(samples: &str) -> usize {
        let mut button = Button::default();
        samples.chars().filter(|&c| button.update(c == '#')).count()
    }

    #[test]
    fn counts_one_press_however_long_it_is_held() {
        assert_eq!(presses("....######......"), 1);
        assert_eq!(presses("....##############################......"), 1);
    }

    #[test]
    fn ignores_bounce_and_glitches() {
        assert_eq!(presses("..#.##.#.#########.#..#......."), 1);
        assert_eq!(presses("..#...##....####....."), 0);
    }

    #[test]
    fn counts_separate_presses() {
        assert_eq!(presses("..######......######......######......"), 3);
    }
}
