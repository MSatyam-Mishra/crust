//! Material 3 theming: ThemeData, ColorScheme, TextTheme and the Theme widget.

use std::rc::Rc;

use crate::color::{Color, Colors};
use crate::framework::{BuildContext, ReadContext, IntoWidget, RenderObjectWidget, Widget};
use crate::render::RenderObject;
use crate::text::{FontWeight, TextStyle};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brightness {
    #[default]
    Light,
    Dark,
}

/// The Material 3 color roles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorScheme {
    pub brightness: Brightness,
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub tertiary: Color,
    pub on_tertiary: Color,
    pub error: Color,
    pub on_error: Color,
    pub surface: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub outline: Color,
    pub outline_variant: Color,
    pub inverse_surface: Color,
    pub on_inverse_surface: Color,
    pub inverse_primary: Color,
    pub shadow: Color,
}

impl ColorScheme {
    /// Generates a light scheme from a seed color (`ColorScheme.fromSeed`).
    pub fn from_seed(seed: Color) -> Self {
        Self::from_seed_with_brightness(seed, Brightness::Light)
    }

    /// Generates a dark scheme from a seed color.
    pub fn from_seed_dark(seed: Color) -> Self {
        Self::from_seed_with_brightness(seed, Brightness::Dark)
    }

    pub fn from_seed_with_brightness(seed: Color, brightness: Brightness) -> Self {
        let (h, s, _) = seed.to_hsl();
        let s = s.max(0.35);
        let tone = |sat: f32, l: f32| Color::from_hsl(h, sat, l);
        let tone_h = |hue: f32, sat: f32, l: f32| Color::from_hsl(hue, sat, l);
        let neutral = (s * 0.12).min(0.12);
        match brightness {
            Brightness::Light => ColorScheme {
                brightness,
                primary: tone(s * 0.75, 0.40),
                on_primary: Colors::WHITE,
                primary_container: tone(s, 0.90),
                on_primary_container: tone(s, 0.12),
                secondary: tone(s * 0.25, 0.40),
                on_secondary: Colors::WHITE,
                secondary_container: tone(s * 0.35, 0.90),
                on_secondary_container: tone(s * 0.3, 0.12),
                tertiary: tone_h(h + 60.0, s * 0.35, 0.40),
                on_tertiary: Colors::WHITE,
                error: Color(0xFFB3_261E),
                on_error: Colors::WHITE,
                surface: tone(neutral * 2.0, 0.985),
                on_surface: tone(neutral, 0.11),
                on_surface_variant: tone(neutral * 1.5, 0.30),
                surface_container_low: tone(neutral * 3.0, 0.96),
                surface_container: tone(neutral * 3.0, 0.94),
                surface_container_high: tone(neutral * 3.0, 0.92),
                surface_container_highest: tone(neutral * 3.0, 0.90),
                outline: tone(neutral, 0.50),
                outline_variant: tone(neutral * 1.5, 0.80),
                inverse_surface: tone(neutral, 0.19),
                on_inverse_surface: tone(neutral, 0.95),
                inverse_primary: tone(s, 0.80),
                shadow: Colors::BLACK,
            },
            Brightness::Dark => ColorScheme {
                brightness,
                primary: tone(s, 0.80),
                on_primary: tone(s, 0.20),
                primary_container: tone(s * 0.8, 0.30),
                on_primary_container: tone(s, 0.90),
                secondary: tone(s * 0.3, 0.80),
                on_secondary: tone(s * 0.3, 0.20),
                secondary_container: tone(s * 0.3, 0.30),
                on_secondary_container: tone(s * 0.35, 0.90),
                tertiary: tone_h(h + 60.0, s * 0.4, 0.80),
                on_tertiary: tone_h(h + 60.0, s * 0.4, 0.20),
                error: Color(0xFFF2_B8B5),
                on_error: Color(0xFF60_1410),
                surface: tone(neutral, 0.07),
                on_surface: tone(neutral, 0.90),
                on_surface_variant: tone(neutral * 1.5, 0.80),
                surface_container_low: tone(neutral * 2.0, 0.10),
                surface_container: tone(neutral * 2.0, 0.12),
                surface_container_high: tone(neutral * 2.0, 0.17),
                surface_container_highest: tone(neutral * 2.0, 0.22),
                outline: tone(neutral, 0.58),
                outline_variant: tone(neutral * 1.5, 0.30),
                inverse_surface: tone(neutral, 0.90),
                on_inverse_surface: tone(neutral, 0.19),
                inverse_primary: tone(s * 0.75, 0.40),
                shadow: Colors::BLACK,
            },
        }
    }
}

impl Default for ColorScheme {
    fn default() -> Self {
        // Flutter's default M3 seed.
        Self::from_seed(Color(0xFF67_50A4))
    }
}

/// Material 3 type scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextTheme {
    pub display_large: TextStyle,
    pub display_medium: TextStyle,
    pub display_small: TextStyle,
    pub headline_large: TextStyle,
    pub headline_medium: TextStyle,
    pub headline_small: TextStyle,
    pub title_large: TextStyle,
    pub title_medium: TextStyle,
    pub title_small: TextStyle,
    pub body_large: TextStyle,
    pub body_medium: TextStyle,
    pub body_small: TextStyle,
    pub label_large: TextStyle,
    pub label_medium: TextStyle,
    pub label_small: TextStyle,
}

impl TextTheme {
    pub fn material3(color: Color) -> Self {
        let s = |size: f32, weight: FontWeight| TextStyle::new().font_size(size).font_weight(weight).color(color);
        TextTheme {
            display_large: s(57.0, FontWeight::W400),
            display_medium: s(45.0, FontWeight::W400),
            display_small: s(36.0, FontWeight::W400),
            headline_large: s(32.0, FontWeight::W400),
            headline_medium: s(28.0, FontWeight::W400),
            headline_small: s(24.0, FontWeight::W400),
            title_large: s(22.0, FontWeight::W400),
            title_medium: s(16.0, FontWeight::W500),
            title_small: s(14.0, FontWeight::W500),
            body_large: s(16.0, FontWeight::W400),
            body_medium: s(14.0, FontWeight::W400),
            body_small: s(12.0, FontWeight::W400),
            label_large: s(14.0, FontWeight::W500),
            label_medium: s(12.0, FontWeight::W500),
            label_small: s(11.0, FontWeight::W500),
        }
    }
}

/// The overall visual theme of a Material app.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeData {
    pub brightness: Brightness,
    pub color_scheme: ColorScheme,
    pub text_theme: TextTheme,
    pub primary_color: Color,
    pub scaffold_background_color: Color,
    pub use_material3: bool,
}

impl ThemeData {
    pub fn new() -> Self {
        Self::from_color_scheme(ColorScheme::default())
    }

    pub fn light() -> Self {
        Self::new()
    }

    pub fn dark() -> Self {
        Self::from_color_scheme(ColorScheme::from_seed_dark(Color(0xFF67_50A4)))
    }

    pub fn from_color_scheme(scheme: ColorScheme) -> Self {
        ThemeData {
            brightness: scheme.brightness,
            color_scheme: scheme,
            text_theme: TextTheme::material3(scheme.on_surface),
            primary_color: scheme.primary,
            scaffold_background_color: scheme.surface,
            use_material3: true,
        }
    }

    /// Replaces the color scheme (and everything derived from it).
    /// Replaces the color scheme and updates everything derived from it (text
    /// colors, primary color, background), keeping fonts and sizes.
    pub fn color_scheme(self, scheme: ColorScheme) -> Self {
        let old_text = self.color_scheme.on_surface;
        let recolor = |s: TextStyle| if s.color.is_none() || s.color == Some(old_text) { s.color(scheme.on_surface) } else { s };
        let t = self.text_theme;
        let text_theme = TextTheme {
            display_large: recolor(t.display_large),
            display_medium: recolor(t.display_medium),
            display_small: recolor(t.display_small),
            headline_large: recolor(t.headline_large),
            headline_medium: recolor(t.headline_medium),
            headline_small: recolor(t.headline_small),
            title_large: recolor(t.title_large),
            title_medium: recolor(t.title_medium),
            title_small: recolor(t.title_small),
            body_large: recolor(t.body_large),
            body_medium: recolor(t.body_medium),
            body_small: recolor(t.body_small),
            label_large: recolor(t.label_large),
            label_medium: recolor(t.label_medium),
            label_small: recolor(t.label_small),
        };
        let background = if self.scaffold_background_color == self.color_scheme.surface {
            scheme.surface
        } else {
            self.scaffold_background_color
        };
        ThemeData {
            brightness: scheme.brightness,
            color_scheme: scheme,
            text_theme,
            primary_color: scheme.primary,
            scaffold_background_color: background,
            use_material3: self.use_material3,
        }
    }

    pub fn scaffold_background_color(mut self, color: Color) -> Self {
        self.scaffold_background_color = color;
        self
    }

    pub fn use_material3(mut self, value: bool) -> Self {
        self.use_material3 = value;
        self
    }

    /// Uses a custom font family for every style in the text theme.
    pub fn font_family(mut self, family: impl Into<crate::text::FontFamily>) -> Self {
        let family = family.into();
        let t = &mut self.text_theme;
        for style in [
            &mut t.display_large, &mut t.display_medium, &mut t.display_small,
            &mut t.headline_large, &mut t.headline_medium, &mut t.headline_small,
            &mut t.title_large, &mut t.title_medium, &mut t.title_small,
            &mut t.body_large, &mut t.body_medium, &mut t.body_small,
            &mut t.label_large, &mut t.label_medium, &mut t.label_small,
        ] {
            *style = style.font_family(family);
        }
        self
    }
}

impl Default for ThemeData {
    fn default() -> Self {
        Self::new()
    }
}

/// Applies a theme to descendant widgets. Read it with `Theme::of(context)`.
pub struct Theme {
    data: Rc<ThemeData>,
    child: Widget,
}

impl Theme {
    pub fn new<M>(data: ThemeData, child: impl IntoWidget<M>) -> Self {
        Theme { data: Rc::new(data), child: child.into_widget() }
    }

    pub fn of(context: &impl ReadContext) -> Rc<ThemeData> {
        context.read::<ThemeData>().unwrap_or_else(|| Rc::new(ThemeData::new()))
    }
}

impl RenderObjectWidget for Theme {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        cx.provide(self.data.clone(), |cx| cx.build_child(0, &self.child))
    }
}
