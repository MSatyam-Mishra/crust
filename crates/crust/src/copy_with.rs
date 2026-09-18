//! Flutter's `copyWith` for every style and configuration type.
//!
//! Each type gets `copy_with()`, which returns a copy, plus one builder method
//! per field, so overrides chain:
//!
//! ```ignore
//! let title = theme.text_theme.title_large.copy_with().font_size(28.0).color(Colors::RED);
//! let dark = theme.copy_with().color_scheme(ColorScheme::from_seed_dark(Colors::TEAL));
//! let padding = EdgeInsets::all(16.0).copy_with().top(0.0);
//! ```
//!
//! In `flutter!` code this is written exactly as in Dart —
//! `style.copyWith(fontSize: 28, color: Colors.red)` — and translated to the chain above.

use crate::color::Color;
use crate::decoration::{Border, BorderSide, BoxDecoration, BoxShadow};
use crate::framework::MediaQueryData;
use crate::geometry::{BorderRadius, BoxConstraints, EdgeInsets, Size};
use crate::material::{Brightness, ButtonStyle, ColorScheme, InputDecoration, TextTheme, ThemeData};
use crate::swiftui::{Font, Frame};
use crate::text::{FontFamily, TextStyle};
use crate::widgets::IconThemeData;

/// `copy_with()` for each type.
macro_rules! copy_with {
    ($($ty:ty),* $(,)?) => {
        $(impl $ty {
            /// Flutter's `copyWith`: a copy to chain field overrides onto.
            pub fn copy_with(&self) -> Self {
                self.clone()
            }
        })*
    };
}

/// A builder per field that sets it directly.
macro_rules! setters {
    ($ty:ty { $($field:ident : $fty:ty),* $(,)? }) => {
        impl $ty {
            $(
                #[doc = concat!("Returns a copy with `", stringify!($field), "` replaced.")]
                pub fn $field(mut self, value: $fty) -> Self {
                    self.$field = value;
                    self
                }
            )*
        }
    };
}

/// A builder per optional field that sets `Some(value)`.
macro_rules! option_setters {
    ($ty:ty { $($field:ident : $fty:ty),* $(,)? }) => {
        impl $ty {
            $(
                #[doc = concat!("Returns a copy with `", stringify!($field), "` set.")]
                pub fn $field(mut self, value: $fty) -> Self {
                    self.$field = Some(value);
                    self
                }
            )*
        }
    };
}

// TextStyle already has `copy_with` and a builder for every field.

copy_with!(
    ColorScheme,
    TextTheme,
    ThemeData,
    IconThemeData,
    ButtonStyle,
    BoxDecoration,
    Border,
    BorderSide,
    BoxShadow,
    EdgeInsets,
    BorderRadius,
    BoxConstraints,
    MediaQueryData,
    InputDecoration,
    Font,
    Frame,
);

setters!(ColorScheme {
    brightness: Brightness,
    primary: Color,
    on_primary: Color,
    primary_container: Color,
    on_primary_container: Color,
    secondary: Color,
    on_secondary: Color,
    secondary_container: Color,
    on_secondary_container: Color,
    tertiary: Color,
    on_tertiary: Color,
    error: Color,
    on_error: Color,
    surface: Color,
    on_surface: Color,
    on_surface_variant: Color,
    surface_container_low: Color,
    surface_container: Color,
    surface_container_high: Color,
    surface_container_highest: Color,
    outline: Color,
    outline_variant: Color,
    inverse_surface: Color,
    on_inverse_surface: Color,
    inverse_primary: Color,
    shadow: Color,
});

setters!(TextTheme {
    display_large: TextStyle,
    display_medium: TextStyle,
    display_small: TextStyle,
    headline_large: TextStyle,
    headline_medium: TextStyle,
    headline_small: TextStyle,
    title_large: TextStyle,
    title_medium: TextStyle,
    title_small: TextStyle,
    body_large: TextStyle,
    body_medium: TextStyle,
    body_small: TextStyle,
    label_large: TextStyle,
    label_medium: TextStyle,
    label_small: TextStyle,
});

impl TextTheme {
    fn map_display(mut self, f: impl Fn(TextStyle) -> TextStyle) -> Self {
        for s in [
            &mut self.display_large, &mut self.display_medium, &mut self.display_small,
            &mut self.headline_large, &mut self.headline_medium, &mut self.headline_small,
        ] {
            *s = f(*s);
        }
        self
    }

    fn map_body(mut self, f: impl Fn(TextStyle) -> TextStyle) -> Self {
        for s in [
            &mut self.title_large, &mut self.title_medium, &mut self.title_small,
            &mut self.body_large, &mut self.body_medium, &mut self.body_small,
            &mut self.label_large, &mut self.label_medium, &mut self.label_small,
        ] {
            *s = f(*s);
        }
        self
    }

    /// Flutter's `TextTheme.apply(...)`: a copy to chain
    /// `.font_family()`, `.body_color()`, `.display_color()`, … onto.
    pub fn apply(&self) -> Self {
        *self
    }

    /// Sets the font family of every style.
    pub fn font_family(self, family: impl Into<FontFamily>) -> Self {
        let family = family.into();
        self.map_display(|s| s.font_family(family)).map_body(|s| s.font_family(family))
    }

    /// Colors the title, body and label styles.
    pub fn body_color(self, color: Color) -> Self {
        self.map_body(|s| s.color(color))
    }

    /// Colors the display and headline styles.
    pub fn display_color(self, color: Color) -> Self {
        self.map_display(|s| s.color(color))
    }

    /// Sets the decoration color of every style.
    pub fn decoration_color(self, color: Color) -> Self {
        self.map_display(|s| s.decoration_color(color)).map_body(|s| s.decoration_color(color))
    }

    /// Multiplies every font size by `factor`.
    pub fn font_size_factor(self, factor: f32) -> Self {
        let scale = move |s: TextStyle| match s.font_size {
            Some(size) => s.font_size(size * factor),
            None => s,
        };
        self.map_display(scale).map_body(scale)
    }

    /// Flutter's `TextTheme.merge`: each style of `other` is merged over this one.
    pub fn merge(&self, other: &TextTheme) -> TextTheme {
        TextTheme {
            display_large: self.display_large.merge(&other.display_large),
            display_medium: self.display_medium.merge(&other.display_medium),
            display_small: self.display_small.merge(&other.display_small),
            headline_large: self.headline_large.merge(&other.headline_large),
            headline_medium: self.headline_medium.merge(&other.headline_medium),
            headline_small: self.headline_small.merge(&other.headline_small),
            title_large: self.title_large.merge(&other.title_large),
            title_medium: self.title_medium.merge(&other.title_medium),
            title_small: self.title_small.merge(&other.title_small),
            body_large: self.body_large.merge(&other.body_large),
            body_medium: self.body_medium.merge(&other.body_medium),
            body_small: self.body_small.merge(&other.body_small),
            label_large: self.label_large.merge(&other.label_large),
            label_medium: self.label_medium.merge(&other.label_medium),
            label_small: self.label_small.merge(&other.label_small),
        }
    }
}

// ThemeData already has `color_scheme`, `scaffold_background_color`,
// `use_material3` and `font_family`.
setters!(ThemeData {
    brightness: Brightness,
    text_theme: TextTheme,
    primary_color: Color,
});

option_setters!(IconThemeData { color: Color, size: f32 });

impl ButtonStyle {
    /// Flutter's `ButtonStyle.merge`: fields of `other` fill in the ones this style leaves unset.
    pub fn merge(&self, other: &ButtonStyle) -> ButtonStyle {
        ButtonStyle {
            background_color: self.background_color.or(other.background_color),
            foreground_color: self.foreground_color.or(other.foreground_color),
            padding: self.padding.or(other.padding),
            elevation: self.elevation.or(other.elevation),
            minimum_size: self.minimum_size.or(other.minimum_size),
            border_radius: self.border_radius.or(other.border_radius),
        }
    }
}

setters!(Border { side: BorderSide });
setters!(BorderSide { color: Color, width: f32 });
setters!(BoxShadow { color: Color, elevation: f32 });

impl BoxShadow {
    /// Flutter's `blurRadius` (Crust's shadows are sized by elevation).
    pub fn blur_radius(self, radius: f32) -> Self {
        self.elevation(radius)
    }
}

setters!(BorderRadius { radius: f32 });

setters!(BoxConstraints {
    min_width: f32,
    max_width: f32,
    min_height: f32,
    max_height: f32,
});

setters!(MediaQueryData {
    size: Size,
    device_pixel_ratio: f32,
    padding: EdgeInsets,
});

impl Font {
    /// Changes the family (`.custom(...)` on an existing font).
    pub fn family(mut self, family: impl Into<FontFamily>) -> Font {
        self.family = Some(family.into());
        self
    }
}

impl Color {
    /// Flutter's `withRed`.
    pub fn with_red(self, r: u8) -> Color {
        Color::from_argb(self.alpha(), r, self.green(), self.blue())
    }

    /// Flutter's `withGreen`.
    pub fn with_green(self, g: u8) -> Color {
        Color::from_argb(self.alpha(), self.red(), g, self.blue())
    }

    /// Flutter's `withBlue`.
    pub fn with_blue(self, b: u8) -> Color {
        Color::from_argb(self.alpha(), self.red(), self.green(), b)
    }
}
