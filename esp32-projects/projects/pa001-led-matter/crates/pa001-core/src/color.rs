//! The light's color and brightness, and what the LED needs to show them.

/// Brightest value sent to one color channel, out of 255.
pub const MAX_BRIGHTNESS: u8 = 64;

/// Brightness steps between two values the LED can show, created by dithering.
const SUBSTEPS: u16 = 4;
const FULL: u16 = MAX_BRIGHTNESS as u16 * SUBSTEPS;

/// Highest brightness level and saturation in Matter.
const MATTER_MAX: u8 = 254;

/// A color as Matter describes it, without its brightness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// The whole range of `hue` is one turn: red, green, blue and back to red.
    HueSaturation { hue: u16, saturation: u8 },
    /// CIE 1931 chromaticity, in units of 1/65536.
    Xy { x: u16, y: u16 },
    /// White, from cool (153, or 6500 K) to warm (500, or 2000 K).
    Temperature { mireds: u16 },
}

/// The colors that a double press goes through.
pub const PRESETS: [Color; 4] = [
    // Hues that also fit Matter's 8-bit hue.
    Color::HueSaturation {
        hue: 0,
        saturation: MATTER_MAX,
    },
    Color::HueSaturation {
        hue: 0x5500,
        saturation: MATTER_MAX,
    },
    Color::HueSaturation {
        hue: 0xaa00,
        saturation: MATTER_MAX,
    },
    Color::Temperature { mireds: 250 },
];

impl Color {
    /// The preset after this one, or the first if this isn't a preset.
    pub fn next_preset(self) -> Self {
        let next = PRESETS
            .iter()
            .position(|&preset| preset == self)
            .map_or(0, |i| (i + 1) % PRESETS.len());
        PRESETS[next]
    }

    /// Amount of red, green and blue light, where the largest is 1.
    fn channels(self) -> [f32; 3] {
        match self {
            Self::HueSaturation { hue, saturation } => {
                let saturation = f32::from(saturation.min(MATTER_MAX)) / f32::from(MATTER_MAX);
                let position = f32::from(hue) * 6.0 / 65536.0;
                // Red, green and blue peak a third of a turn apart.
                [0.0, 2.0, 4.0].map(|peak| {
                    let distance = (position - peak).abs();
                    let distance = distance.min(6.0 - distance);
                    let pure = (2.0 - distance).clamp(0.0, 1.0);
                    srgb_to_linear(1.0 - saturation * (1.0 - pure))
                })
            }
            Self::Xy { x, y } => xy_to_channels(f32::from(x) / 65536.0, f32::from(y) / 65536.0),
            Self::Temperature { mireds } => {
                let (x, y) = temperature_to_xy(mireds);
                xy_to_channels(x, y)
            }
        }
    }
}

/// Everything that a user can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    pub on: bool,
    /// Brightness from 1 to 254.
    pub level: u8,
    pub color: Color,
}

impl Light {
    pub fn shade(self) -> Shade {
        if !self.on {
            return Shade([0; 3]);
        }
        // Even the lowest level must stay visible.
        let brightest = (luminance(self.level) * f32::from(FULL)).max(1.0);
        Shade(
            self.color
                .channels()
                .map(|channel| (channel * brightest + 0.5) as u16),
        )
    }
}

/// Red, green and blue for the LED, more finely than it can show in one update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shade([u16; 3]);

impl Shade {
    /// The values for one LED update. Successive updates alternate between
    /// neighbouring values to hide the steps, so `frame` must count them.
    pub fn frame(self, frame: u32) -> Rgb {
        let offset = [0, 2, 1, 3][(frame % 4) as usize];
        let [r, g, b] = self.0.map(|value| ((value + offset) / SUBSTEPS) as u8);
        Rgb { r, g, b }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Share of the full light for a brightness level. Follows how eyes see
/// lightness (CIE L*), so equal steps look equal.
fn luminance(level: u8) -> f32 {
    let lightness = f32::from(level.min(MATTER_MAX)) * 100.0 / f32::from(MATTER_MAX);
    if lightness <= 8.0 {
        lightness / 903.3
    } else {
        let root = (lightness + 16.0) / 116.0;
        root * root * root
    }
}

/// Converts a screen color value to an amount of light. This approximation is
/// within 0.002 of the exact curve and only multiplies.
fn srgb_to_linear(value: f32) -> f32 {
    value * (value * (value * 0.305_306 + 0.682_171_1) + 0.012_522_9)
}

fn xy_to_channels(x: f32, y: f32) -> [f32; 3] {
    let y = y.max(1.0 / 65536.0);
    let (x, z) = (x / y, (1.0 - x - y) / y);
    // XYZ to linear sRGB, for a luminance of 1. Colors that the LED can't show
    // have a negative channel.
    let channels = [
        3.240_454 * x - 1.537_139 - 0.498_531 * z,
        -0.969_266 * x + 1.876_011 + 0.041_556 * z,
        0.055_643 * x - 0.204_026 + 1.057_225 * z,
    ]
    .map(|channel| channel.max(0.0));
    let largest = channels.into_iter().fold(0.0, f32::max);
    channels.map(|channel| channel / largest)
}

/// Color of an ideal glowing object, by Kim et al. (2002), for 1667 to 25000 K.
fn temperature_to_xy(mireds: u16) -> (f32, f32) {
    // Thousands of kelvins, inverted.
    let t = f32::from(mireds.clamp(40, 599)) / 1000.0;
    let x = if t >= 0.25 {
        ((-0.266_124 * t - 0.234_359) * t + 0.877_696) * t + 0.179_910
    } else {
        ((-3.025_847 * t + 2.107_038) * t + 0.222_635) * t + 0.240_390
    };
    let y = if t >= 0.45 {
        ((-1.106_381 * x - 1.348_11) * x + 2.185_558) * x - 0.202_197
    } else if t >= 0.25 {
        ((-0.954_948 * x - 1.374_186) * x + 2.091_37) * x - 0.167_489
    } else {
        ((3.081_758 * x - 5.873_387) * x + 3.751_13) * x - 0.370_015
    };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = PRESETS[0];
    const WHITE: Color = PRESETS[3];

    fn hs(degrees: u32, saturation: u8) -> Color {
        Color::HueSaturation {
            hue: (degrees * 65536 / 360) as u16,
            saturation,
        }
    }

    fn xy(x: f32, y: f32) -> Color {
        Color::Xy {
            x: (x * 65536.0) as u16,
            y: (y * 65536.0) as u16,
        }
    }

    fn lit(level: u8, color: Color) -> Light {
        Light {
            on: true,
            level,
            color,
        }
    }

    #[track_caller]
    fn assert_close(color: Color, expected: [f32; 3], tolerance: f32) {
        let channels = color.channels();
        for (channel, expected) in channels.into_iter().zip(expected) {
            assert!(
                (channel - expected).abs() <= tolerance,
                "{color:?}: {channels:?}"
            );
        }
    }

    /// Colors of every kind, spread over their whole ranges.
    fn many_colors() -> impl Iterator<Item = Color> {
        let hs = (0..=u16::MAX)
            .step_by(1311)
            .flat_map(|hue| [0, 60, 127, 254, 255].map(|s| (hue, s)))
            .map(|(hue, saturation)| Color::HueSaturation { hue, saturation });
        let xy = (0..=u16::MAX).step_by(3277).flat_map(|x| {
            (0..=u16::MAX)
                .step_by(3277)
                .map(move |y| Color::Xy { x, y })
        });
        let white = (0..=1000)
            .step_by(7)
            .chain([u16::MAX])
            .map(|mireds| Color::Temperature { mireds });
        hs.chain(xy).chain(white)
    }

    #[test]
    fn hue_goes_around_the_color_wheel() {
        for (degrees, expected) in [
            (0, [1.0, 0.0, 0.0]),
            (60, [1.0, 1.0, 0.0]),
            (120, [0.0, 1.0, 0.0]),
            (180, [0.0, 1.0, 1.0]),
            (240, [0.0, 0.0, 1.0]),
            (300, [1.0, 0.0, 1.0]),
        ] {
            assert_close(hs(degrees, 254), expected, 0.001);
            assert_close(hs(degrees, 0), [1.0; 3], 0.001);
        }
        // Orange (255, 128, 0) and pink (255, 128, 128) on a screen.
        assert_close(hs(30, 254), [1.0, 0.216, 0.0], 0.005);
        assert_close(hs(0, 127), [1.0, 0.216, 0.216], 0.005);
    }

    #[test]
    fn xy_matches_the_srgb_corners_and_white() {
        assert_close(xy(0.64, 0.33), [1.0, 0.0, 0.0], 0.002);
        assert_close(xy(0.30, 0.60), [0.0, 1.0, 0.0], 0.002);
        assert_close(xy(0.15, 0.06), [0.0, 0.0, 1.0], 0.002);
        assert_close(xy(0.3127, 0.3290), [1.0; 3], 0.005);
    }

    #[test]
    fn whites_get_steadily_warmer() {
        // The 6500 K of a glowing object is slightly pinker than sRGB white.
        assert_close(Color::Temperature { mireds: 153 }, [1.0; 3], 0.07);

        let mut previous = Color::Temperature { mireds: 153 }.channels();
        for mireds in 154..=500 {
            let channels = Color::Temperature { mireds }.channels();
            assert!(channels[0] > 0.999, "{mireds}: {channels:?}");
            for i in [1, 2] {
                let drop = previous[i] - channels[i];
                assert!((-0.001..0.015).contains(&drop), "{mireds}: {channels:?}");
            }
            previous = channels;
        }
        // 2000 K, like candlelight.
        assert_close(Color::Temperature { mireds: 500 }, [1.0, 0.25, 0.01], 0.03);
    }

    #[test]
    fn every_color_is_valid_and_stays_within_the_brightness_limit() {
        for color in many_colors() {
            let channels = color.channels();
            assert!(
                channels.iter().all(|c| (0.0..=1.0001).contains(c)),
                "{color:?}: {channels:?}"
            );
            assert!(
                channels.iter().any(|&c| c > 0.999),
                "{color:?}: {channels:?}"
            );
            for level in [0, 1, 127, 254, 255] {
                for frame in 0..4 {
                    let Rgb { r, g, b } = lit(level, color).shade().frame(frame);
                    assert!(r.max(g).max(b) <= MAX_BRIGHTNESS, "{color:?} at {level}");
                }
            }
        }
        let full = lit(254, RED).shade().frame(0);
        assert_eq!((full.r, full.g, full.b), (MAX_BRIGHTNESS, 0, 0));
    }

    #[test]
    fn brightness_rises_smoothly_and_is_never_dark() {
        for color in [RED, WHITE, hs(30, 200)] {
            let mut previous = [0; 3];
            for level in 1..=254 {
                let Shade(shade) = lit(level, color).shade();
                assert!(shade.iter().any(|&c| c > 0), "level {level} is dark");
                for (now, before) in shade.into_iter().zip(previous) {
                    assert!(now >= before, "level {level} is darker than the last");
                    assert!(now - before <= 3, "level {level} jumps");
                }
                previous = shade;
            }
        }
        // Half looks half as bright, which takes much less than half the light.
        let Shade([half, ..]) = lit(127, RED).shade();
        assert!((40..56).contains(&half), "{half} of {FULL}");
    }

    #[test]
    fn off_is_dark_whatever_the_color() {
        for color in many_colors() {
            let light = Light {
                on: false,
                level: 254,
                color,
            };
            for frame in 0..4 {
                assert_eq!(light.shade().frame(frame), Rgb { r: 0, g: 0, b: 0 });
            }
        }
    }

    #[test]
    fn four_updates_average_to_the_exact_shade() {
        for value in 0..=FULL {
            let shade = Shade([value, FULL - value, 0]);
            // Any four in a row, also where the counter wraps.
            for start in [0, 1, 2, 3, u32::MAX - 1] {
                let frames = [0, 1, 2, 3].map(|i| shade.frame(start.wrapping_add(i)));
                let sum = |channel: fn(&Rgb) -> u8| {
                    frames.iter().map(|f| u16::from(channel(f))).sum::<u16>()
                };
                assert_eq!([sum(|f| f.r), sum(|f| f.g), sum(|f| f.b)], shade.0);

                let reds = frames.map(|f| f.r);
                let spread = reds.iter().max().unwrap() - reds.iter().min().unwrap();
                assert!(spread <= 1, "{value}: {reds:?}");
            }
        }
    }

    #[test]
    fn presets_repeat_and_start_from_red() {
        let mut color = hs(200, 90);
        let mut seen = vec![];
        for _ in 0..5 {
            color = color.next_preset();
            seen.push(color);
        }
        assert_eq!(seen, [RED, PRESETS[1], PRESETS[2], WHITE, RED]);

        assert_close(PRESETS[1], [0.0, 1.0, 0.0], 0.01);
        assert_close(PRESETS[2], [0.0, 0.0, 1.0], 0.01);
    }
}
