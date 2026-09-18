//! Colors, using Flutter's `0xAARRGGBB` representation.

use std::fmt;

/// A 32-bit ARGB color, e.g. `Color(0xFF2196F3)`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Color(pub u32);

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Color(0x{:08X})", self.0)
    }
}

impl Color {
    pub const fn new(argb: u32) -> Self {
        Color(argb)
    }

    pub const fn from_argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Color(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32)
    }

    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self::from_argb(255, r, g, b)
    }

    pub fn from_rgbo(r: u8, g: u8, b: u8, opacity: f32) -> Self {
        Self::from_argb((opacity.clamp(0.0, 1.0) * 255.0).round() as u8, r, g, b)
    }

    pub const fn alpha(&self) -> u8 {
        (self.0 >> 24) as u8
    }

    pub const fn red(&self) -> u8 {
        (self.0 >> 16) as u8
    }

    pub const fn green(&self) -> u8 {
        (self.0 >> 8) as u8
    }

    pub const fn blue(&self) -> u8 {
        self.0 as u8
    }

    pub fn opacity(&self) -> f32 {
        self.alpha() as f32 / 255.0
    }

    pub const fn with_alpha(self, a: u8) -> Color {
        Color((self.0 & 0x00FF_FFFF) | ((a as u32) << 24))
    }

    pub fn with_opacity(self, opacity: f32) -> Color {
        self.with_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub fn is_transparent(&self) -> bool {
        self.alpha() == 0
    }

    /// Linearly interpolates between two colors.
    pub fn lerp(a: Color, b: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color::from_argb(
            mix(a.alpha(), b.alpha()),
            mix(a.red(), b.red()),
            mix(a.green(), b.green()),
            mix(a.blue(), b.blue()),
        )
    }

    /// Composites `foreground` over `background` (source-over).
    pub fn alpha_blend(foreground: Color, background: Color) -> Color {
        let fa = foreground.opacity();
        if fa >= 1.0 {
            return foreground;
        }
        let ba = background.opacity();
        let out_a = fa + ba * (1.0 - fa);
        if out_a <= 0.0 {
            return Color(0);
        }
        let ch = |f: u8, b: u8| {
            ((f as f32 * fa + b as f32 * ba * (1.0 - fa)) / out_a).round() as u8
        };
        Color::from_argb(
            (out_a * 255.0).round() as u8,
            ch(foreground.red(), background.red()),
            ch(foreground.green(), background.green()),
            ch(foreground.blue(), background.blue()),
        )
    }

    /// A Material-style shade of this color: 50 (lightest) … 500 (this color) … 900 (darkest).
    pub fn shade(self, shade: u16) -> Color {
        let (target, t) = match shade {
            50 => (Colors::WHITE, 0.90),
            100 => (Colors::WHITE, 0.75),
            200 => (Colors::WHITE, 0.55),
            300 => (Colors::WHITE, 0.35),
            400 => (Colors::WHITE, 0.18),
            600 => (Colors::BLACK, 0.12),
            700 => (Colors::BLACK, 0.25),
            800 => (Colors::BLACK, 0.38),
            900 => (Colors::BLACK, 0.52),
            _ => return self,
        };
        Color::lerp(self, target, t).with_alpha(self.alpha())
    }

    /// Returns (hue in degrees, saturation 0..1, lightness 0..1).
    pub fn to_hsl(&self) -> (f32, f32, f32) {
        let r = self.red() as f32 / 255.0;
        let g = self.green() as f32 / 255.0;
        let b = self.blue() as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) / 2.0;
        if (max - min).abs() < f32::EPSILON {
            return (0.0, 0.0, l);
        }
        let d = max - min;
        let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        let h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h * 60.0, s, l)
    }

    pub fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> Color {
        let h = hue.rem_euclid(360.0) / 360.0;
        let s = saturation.clamp(0.0, 1.0);
        let l = lightness.clamp(0.0, 1.0);
        if s == 0.0 {
            let v = (l * 255.0).round() as u8;
            return Color::from_rgb(v, v, v);
        }
        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let p = 2.0 * l - q;
        let hue_to_rgb = |mut t: f32| {
            if t < 0.0 {
                t += 1.0;
            }
            if t > 1.0 {
                t -= 1.0;
            }
            let v = if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            };
            (v * 255.0).round() as u8
        };
        Color::from_rgb(hue_to_rgb(h + 1.0 / 3.0), hue_to_rgb(h), hue_to_rgb(h - 1.0 / 3.0))
    }
}

/// The Material Design color palette: `Colors::BLUE`, `Colors::DEEP_PURPLE`, ...
pub struct Colors;

impl Colors {
    pub const TRANSPARENT: Color = Color(0x0000_0000);
    pub const BLACK: Color = Color(0xFF00_0000);
    pub const BLACK87: Color = Color(0xDD00_0000);
    pub const BLACK54: Color = Color(0x8A00_0000);
    pub const BLACK45: Color = Color(0x7300_0000);
    pub const BLACK38: Color = Color(0x6100_0000);
    pub const BLACK26: Color = Color(0x4200_0000);
    pub const BLACK12: Color = Color(0x1F00_0000);
    pub const WHITE: Color = Color(0xFFFF_FFFF);
    pub const WHITE70: Color = Color(0xB3FF_FFFF);
    pub const WHITE54: Color = Color(0x8AFF_FFFF);
    pub const WHITE38: Color = Color(0x62FF_FFFF);
    pub const WHITE24: Color = Color(0x3DFF_FFFF);
    pub const WHITE12: Color = Color(0x1FFF_FFFF);

    pub const RED: Color = Color(0xFFF4_4336);
    pub const PINK: Color = Color(0xFFE9_1E63);
    pub const PURPLE: Color = Color(0xFF9C_27B0);
    pub const DEEP_PURPLE: Color = Color(0xFF67_3AB7);
    pub const INDIGO: Color = Color(0xFF3F_51B5);
    pub const BLUE: Color = Color(0xFF21_96F3);
    pub const LIGHT_BLUE: Color = Color(0xFF03_A9F4);
    pub const CYAN: Color = Color(0xFF00_BCD4);
    pub const TEAL: Color = Color(0xFF00_9688);
    pub const GREEN: Color = Color(0xFF4C_AF50);
    pub const LIGHT_GREEN: Color = Color(0xFF8B_C34A);
    pub const LIME: Color = Color(0xFFCD_DC39);
    pub const YELLOW: Color = Color(0xFFFF_EB3B);
    pub const AMBER: Color = Color(0xFFFF_C107);
    pub const ORANGE: Color = Color(0xFFFF_9800);
    pub const DEEP_ORANGE: Color = Color(0xFFFF_5722);
    pub const BROWN: Color = Color(0xFF79_5548);
    pub const GREY: Color = Color(0xFF9E_9E9E);
    pub const BLUE_GREY: Color = Color(0xFF60_7D8B);
    pub const GRAY: Color = Colors::GREY;
    pub const CLEAR: Color = Colors::TRANSPARENT;

    pub const GREY_50: Color = Color(0xFFFA_FAFA);
    pub const GREY_100: Color = Color(0xFFF5_F5F5);
    pub const GREY_200: Color = Color(0xFFEE_EEEE);
    pub const GREY_300: Color = Color(0xFFE0_E0E0);
    pub const GREY_400: Color = Color(0xFFBD_BDBD);
    pub const GREY_500: Color = Color(0xFF9E_9E9E);
    pub const GREY_600: Color = Color(0xFF75_7575);
    pub const GREY_700: Color = Color(0xFF61_6161);
    pub const GREY_800: Color = Color(0xFF42_4242);
    pub const GREY_900: Color = Color(0xFF21_2121);
}
