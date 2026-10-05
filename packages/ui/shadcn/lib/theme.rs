//! shadcn/ui's design tokens.
//!
//! shadcn keeps its colours as CSS variables in oklch and everything else —
//! radius, text sizes, heights, padding — as Tailwind classes. Those are the
//! numbers here, converted once: `oklch(0.205 0 0)` is `#171717`, `rounded-md`
//! is 8 logical pixels, `h-9` is 36, `text-sm` is 14.
//!
//! A theme goes in the tree once, at the root, and every component reads it.

use crust::widgets::*;

/// The colours shadcn names, in the pairs it names them in: a surface, and the
/// text that goes on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub background: Color,
    pub foreground: Color,
    pub card: Color,
    pub card_foreground: Color,
    pub popover: Color,
    pub popover_foreground: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub secondary: Color,
    pub secondary_foreground: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    pub accent: Color,
    pub accent_foreground: Color,
    pub destructive: Color,
    pub destructive_foreground: Color,
    pub border: Color,
    pub input: Color,
    pub ring: Color,
}

/// Tailwind's spacing step, which shadcn's classes are written in: `px-4` is
/// four of these, `gap-2` is two.
pub const SPACE: f32 = 4.0;

/// `rounded-sm` through `rounded-xl`, derived from `--radius: 0.625rem` the way
/// shadcn's stylesheet derives them: the base, less 4, less 2, plus 4.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
}

impl Default for Radius {
    fn default() -> Self {
        // --radius: 0.625rem, which is 10px at the default root font size.
        Radius { sm: 6.0, md: 8.0, lg: 10.0, xl: 14.0 }
    }
}

/// The type scale shadcn uses: `text-xs`, `text-sm` and the base size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    pub xs: f32,
    pub sm: f32,
    pub base: f32,
    pub lg: f32,
}

impl Default for TypeScale {
    fn default() -> Self {
        TypeScale { xs: 12.0, sm: 14.0, base: 16.0, lg: 18.0 }
    }
}

/// A whole shadcn theme: the colours, the corner radii and the type scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub colors: Colors,
    pub radius: Radius,
    pub text: TypeScale,
    /// The family everything is set in. `None` leaves it to the platform,
    /// which is what a desktop app wants; a web app has to name one, because
    /// a browser lends a page no fonts.
    pub font: Option<FontFamily>,
    /// Whether this is the dark theme, for the few places that differ.
    pub dark: bool,
}

impl Theme {
    /// The light theme, from shadcn's own `:root`.
    pub fn light() -> Theme {
        Theme {
            colors: Colors {
                background: hex(0xFFFFFF),         // oklch(1 0 0)
                foreground: hex(0x0A0A0A),         // oklch(0.145 0 0)
                card: hex(0xFFFFFF),
                card_foreground: hex(0x0A0A0A),
                popover: hex(0xFFFFFF),
                popover_foreground: hex(0x0A0A0A),
                primary: hex(0x171717),            // oklch(0.205 0 0)
                primary_foreground: hex(0xFAFAFA), // oklch(0.985 0 0)
                secondary: hex(0xF5F5F5),          // oklch(0.97 0 0)
                secondary_foreground: hex(0x171717),
                muted: hex(0xF5F5F5),
                muted_foreground: hex(0x737373),   // oklch(0.556 0 0)
                accent: hex(0xF5F5F5),
                accent_foreground: hex(0x171717),
                destructive: hex(0xE7000B),        // oklch(0.577 0.245 27.325)
                destructive_foreground: hex(0xFFFFFF),
                border: hex(0xE5E5E5),             // oklch(0.922 0 0)
                input: hex(0xE5E5E5),
                ring: hex(0xA1A1A1),               // oklch(0.708 0 0)
            },
            radius: Radius::default(),
            text: TypeScale::default(),
            font: None,
            dark: false,
        }
    }

    /// The dark theme, from shadcn's own `.dark`.
    pub fn dark() -> Theme {
        Theme {
            colors: Colors {
                background: hex(0x0A0A0A),
                foreground: hex(0xFAFAFA),
                card: hex(0x171717),
                card_foreground: hex(0xFAFAFA),
                popover: hex(0x171717),
                popover_foreground: hex(0xFAFAFA),
                primary: hex(0xE5E5E5),            // oklch(0.922 0 0)
                primary_foreground: hex(0x171717),
                secondary: hex(0x262626),          // oklch(0.269 0 0)
                secondary_foreground: hex(0xFAFAFA),
                muted: hex(0x262626),
                muted_foreground: hex(0xA1A1A1),   // oklch(0.708 0 0)
                accent: hex(0x262626),
                accent_foreground: hex(0xFAFAFA),
                destructive: hex(0xFF6467),        // oklch(0.704 0.191 22.216)
                destructive_foreground: hex(0xFFFFFF),
                // `oklch(1 0 0 / 10%)` and `/ 15%`: the foreground, barely there.
                border: Color::from_argb(26, 0xFF, 0xFF, 0xFF),
                input: Color::from_argb(38, 0xFF, 0xFF, 0xFF),
                ring: hex(0x737373),               // oklch(0.556 0 0)
            },
            radius: Radius::default(),
            text: TypeScale::default(),
            font: None,
            dark: true,
        }
    }

    /// The theme in scope. Falls back to the light one, so a component used
    /// outside a [`Shadcn`] still looks like shadcn rather than like nothing.
    pub fn of(context: &impl ReadContext) -> Theme {
        Provider::<Theme>::of(context).map(|t| *t).unwrap_or_else(Theme::light)
    }

    /// Swaps the palette while keeping the radii and the type scale.
    pub fn with_colors(mut self, colors: Colors) -> Theme {
        self.colors = colors;
        self
    }

    /// Changes `--radius`, the way a shadcn project does in its stylesheet.
    /// Every other radius is derived from it.
    pub fn with_radius(mut self, base: f32) -> Theme {
        self.radius = Radius { sm: base - 4.0, md: base - 2.0, lg: base, xl: base + 4.0 };
        self
    }

    /// Sets the family everything is drawn in, as a shadcn project sets
    /// `--font-sans`. A web app needs this: a browser lends a page no fonts,
    /// so the app brings one and names it here.
    pub fn with_font(mut self, family: impl Into<FontFamily>) -> Theme {
        self.font = Some(family.into());
        self
    }

    /// `text-sm`, which is what most of shadcn is set in.
    pub fn body(&self) -> TextStyle {
        let style = TextStyle::new().font_size(self.text.sm).color(self.colors.foreground).height(1.43);
        match self.font {
            Some(family) => style.font_family(family),
            None => style,
        }
    }

    /// The theme's family applied to a style built from scratch — what a
    /// component uses when it needs a size the scale does not name.
    pub fn font(&self, style: TextStyle) -> TextStyle {
        match self.font {
            Some(family) => style.font_family(family),
            None => style,
        }
    }

    /// `text-sm text-muted-foreground`, for descriptions, hints and placeholders.
    pub fn muted(&self) -> TextStyle {
        self.body().color(self.colors.muted_foreground)
    }

    /// The `hover:bg-accent` tint — a colour laid over whatever is under it.
    pub(crate) fn hover_overlay(&self) -> Color {
        self.colors.foreground.with_opacity(if self.dark { 0.10 } else { 0.06 })
    }

    /// `ring-ring/50`, the halo a focused control wears.
    pub(crate) fn ring(&self) -> Color {
        self.colors.ring.with_opacity(0.5)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::light()
    }
}

/// Puts a theme in the tree and paints the page in its background colour.
/// Every component from this package reads the nearest one.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// struct App;
///
/// impl StatelessWidget for App {
///     fn build(&self, _context: &mut BuildContext) -> Widget {
///         Shadcn::dark(Center::new(Button::new("Continue"))).into_widget()
///     }
/// }
/// ```
pub struct Shadcn {
    theme: Theme,
    child: Widget,
}

impl Shadcn {
    pub fn new<M>(theme: Theme, child: impl IntoWidget<M>) -> Self {
        Shadcn { theme, child: child.into_widget() }
    }

    /// The light theme, for `Shadcn::light(app)`.
    pub fn light<M>(child: impl IntoWidget<M>) -> Self {
        Shadcn::new(Theme::light(), child)
    }

    /// The dark theme.
    pub fn dark<M>(child: impl IntoWidget<M>) -> Self {
        Shadcn::new(Theme::dark(), child)
    }
}

impl StatelessWidget for Shadcn {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let theme = self.theme;
        Provider::new(
            theme,
            DefaultTextStyle::new(
                theme.body(),
                // The overlay goes inside the theme, so a dialog it holds
                // reads the same colours as the page that opened it.
                ColoredBox::new(theme.colors.background, Overlay::new(self.child.clone())),
            ),
        )
        .into_widget()
    }
}

/// Tailwind's `/30` on a colour that is already translucent — `bg-input/30`
/// where `--input` is `oklch(1 0 0 / 15%)` is white at four and a half per
/// cent, not at thirty. Replacing the alpha instead of scaling it is how a
/// hairline turns into a slab.
pub(crate) fn scale_alpha(color: Color, factor: f32) -> Color {
    color.with_alpha((color.alpha() as f32 * factor).round().clamp(0.0, 255.0) as u8)
}

/// An opaque colour written the way CSS writes one: `hex(0xE5E5E5)`.
pub const fn hex(rgb: u32) -> Color {
    Color(0xFF00_0000 | rgb)
}
