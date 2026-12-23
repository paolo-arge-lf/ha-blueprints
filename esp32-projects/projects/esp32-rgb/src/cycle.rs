//! Position on the color wheel over time.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    Fast,
    Slow,
}

impl Speed {
    /// Time for one full turn of the color wheel.
    pub const fn seconds_per_turn(self) -> u32 {
        match self {
            Speed::Fast => 5,
            Speed::Slow => 120,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Speed::Fast => Speed::Slow,
            Speed::Slow => Speed::Fast,
        }
    }
}

pub struct ColorCycle {
    phase: u32,
    speed: Speed,
}

impl ColorCycle {
    pub const fn new(speed: Speed) -> Self {
        Self { phase: 0, speed }
    }

    pub const fn phase(&self) -> u32 {
        self.phase
    }

    pub const fn speed(&self) -> Speed {
        self.speed
    }

    /// Changes speed and keeps the current color.
    pub fn toggle_speed(&mut self) {
        self.speed = self.speed.toggled();
    }

    /// Moves along the wheel. Returns `true` when this completes a turn.
    pub fn advance(&mut self, elapsed_us: u32) -> bool {
        let turn_us = u64::from(self.speed.seconds_per_turn()) * 1_000_000;
        let step = (u64::from(elapsed_us) << 32) / turn_us;
        let (phase, wrapped) = self.phase.overflowing_add(step as u32);
        self.phase = phase;
        wrapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_US: u32 = 4_000;

    fn seconds_for_one_turn(speed: Speed) -> f64 {
        let mut cycle = ColorCycle::new(speed);
        let mut frames = 1;
        while !cycle.advance(FRAME_US) {
            frames += 1;
        }
        f64::from(frames) * f64::from(FRAME_US) / 1e6
    }

    #[test]
    fn turns_take_5_seconds_and_2_minutes() {
        assert!((seconds_for_one_turn(Speed::Fast) - 5.0).abs() < 0.01);
        assert!((seconds_for_one_turn(Speed::Slow) - 120.0).abs() < 0.01);
    }

    #[test]
    fn toggling_keeps_the_color() {
        let mut cycle = ColorCycle::new(Speed::Fast);
        cycle.advance(1_234_567);
        let before = cycle.phase();
        cycle.toggle_speed();
        assert_eq!((cycle.phase(), cycle.speed()), (before, Speed::Slow));
        cycle.toggle_speed();
        assert_eq!((cycle.phase(), cycle.speed()), (before, Speed::Fast));
    }
}
