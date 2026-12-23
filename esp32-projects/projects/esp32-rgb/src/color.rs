//! Color wheel and brightness.

/// Brightest value sent to one color channel, out of 255.
pub const MAX_BRIGHTNESS: u8 = 64;

/// Brightness steps between two values the LED can show, created by dithering.
const SUBSTEPS: u16 = 4;
const FULL: u16 = MAX_BRIGHTNESS as u16 * SUBSTEPS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Color at `phase` on the wheel, where the whole `u32` range is one turn:
/// red, yellow, green, cyan, blue, magenta and back to red.
///
/// `frame` counts LED updates. At this brightness each channel has few levels,
/// so successive frames alternate between neighbouring ones to hide the steps.
pub fn wheel(phase: u32, frame: u32) -> Rgb {
    let position = u64::from(phase) * 6;
    let sector = position >> 32;
    let rising = ((u64::from(position as u32) * u64::from(FULL)) >> 32) as u16;
    let falling = FULL - rising;

    let (r, g, b) = match sector {
        0 => (FULL, rising, 0),
        1 => (falling, FULL, 0),
        2 => (0, FULL, rising),
        3 => (0, falling, FULL),
        4 => (rising, 0, FULL),
        _ => (FULL, 0, falling),
    };

    let offset = [0, 2, 1, 3][(frame % 4) as usize];
    let dither = |level: u16| ((level + offset) / SUBSTEPS) as u8;
    Rgb {
        r: dither(r),
        g: dither(g),
        b: dither(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TURN: u64 = 1 << 32;

    fn at(sixths: u64) -> Rgb {
        wheel((TURN * sixths / 6 + 1) as u32, 0)
    }

    fn levels(phase: u32) -> [i32; 3] {
        (0..4).fold([0; 3], |sum, frame| {
            let c = wheel(phase, frame);
            [
                sum[0] + i32::from(c.r),
                sum[1] + i32::from(c.g),
                sum[2] + i32::from(c.b),
            ]
        })
    }

    #[test]
    fn visits_the_six_main_colors_in_order() {
        let m = MAX_BRIGHTNESS;
        let expected = [
            (m, 0, 0),
            (m, m, 0),
            (0, m, 0),
            (0, m, m),
            (0, 0, m),
            (m, 0, m),
        ];
        for (i, (r, g, b)) in expected.into_iter().enumerate() {
            assert_eq!(at(i as u64), Rgb { r, g, b }, "sixth {i}");
        }
    }

    #[test]
    fn never_jumps_including_at_the_wrap() {
        const SAMPLES: u64 = 6000;
        let mut previous = levels(((SAMPLES - 1) * TURN / SAMPLES) as u32);
        for i in 0..SAMPLES {
            let current = levels((i * TURN / SAMPLES) as u32);
            for channel in 0..3 {
                assert!(
                    (current[channel] - previous[channel]).abs() <= 1,
                    "sample {i}"
                );
            }
            previous = current;
        }
    }

    #[test]
    fn never_exceeds_the_brightness_limit() {
        for i in 0..6000 {
            for frame in 0..4 {
                let c = wheel((i * TURN / 6000) as u32, frame);
                assert!(c.r.max(c.g).max(c.b) <= MAX_BRIGHTNESS);
            }
        }
    }
}
