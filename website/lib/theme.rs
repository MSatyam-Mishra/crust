//! The colours, type sizes and spacing the site is built from.
//!
//! The palette follows swift.org, whose look this site was asked for: a very
//! dark teal-black rather than grey, navy surfaces stacked on it, and one warm
//! accent doing all the work. The numbers below came off swift.org's own
//! stylesheet rather than from a screenshot, so the dark mode in particular is
//! the real thing — `#051416` is not a colour anybody guesses.
//!
//! The accent is Crust's own orange, not Swift's `#F05138`. Borrowing a
//! layout is fair; borrowing a brand colour is how you end up looking like a
//! counterfeit of the thing you admire.

use crust::widgets::*;

/// Every colour the site uses. Two of these exist: [`Palette::light`] and
/// [`Palette::dark`].
#[derive(Clone, Copy)]
pub struct Palette {
    /// Behind everything.
    pub background: Color,
    /// A band that needs to sit apart from the background.
    pub surface: Color,
    /// A card on top of either.
    pub card: Color,
    /// Hairlines, and the outline of a card.
    pub border: Color,
    /// Body text.
    pub text: Color,
    /// Text that should recede: captions, secondary lines.
    pub muted: Color,
    /// The one warm colour. Links, the primary button, the logo.
    pub accent: Color,
    /// Text that sits on top of [`Palette::accent`].
    pub on_accent: Color,
    /// Behind a block of code.
    pub code_background: Color,
    /// The top and bottom of the hero's wash.
    pub hero_top: Color,
    pub hero_bottom: Color,
    /// Whether this is the dark one, for the few places that need to know.
    pub dark: bool,
}

impl Palette {
    /// swift.org's light mode: near-white, with text almost black but faintly
    /// green — `#051416`, not `#000000`.
    pub fn light() -> Palette {
        Palette {
            background: Color(0xFFFFFFFF),
            surface: Color(0xFFFAFAFA),
            card: Color(0xFFFFFFFF),
            border: Color(0xFFE2E2E2),
            text: Color(0xFF051416),
            muted: Color(0xFF6B7280),
            accent: ACCENT,
            on_accent: Color(0xFFFFFFFF),
            code_background: Color(0xFFF6F6F7),
            // Swift warms the top of its hero and fades to the page. The same
            // move, in Crust's orange.
            hero_top: Color(0xFFFFF1E7),
            hero_bottom: Color(0xFFFFFFFF),
            dark: false,
        }
    }

    /// swift.org's dark mode, which is the distinctive one: a dark teal-black
    /// page with navy cards on it, not a grey-on-grey stack.
    pub fn dark() -> Palette {
        Palette {
            background: Color(0xFF051416),
            surface: Color(0xFF0A1C20),
            card: Color(0xFF111727),
            border: Color(0xFF384461),
            text: Color(0xFFFFFFFF),
            muted: Color(0xFFA8B3C4),
            accent: ACCENT_DARK,
            on_accent: Color(0xFF1A0A02),
            code_background: Color(0xFF111727),
            hero_top: Color(0xFF0E2733),
            hero_bottom: Color(0xFF051416),
            dark: true,
        }
    }

    /// shadcn's own tokens, for the documentation.
    ///
    /// The docs show live shadcn components, and a shadcn component on a page
    /// painted in some other palette looks pasted in — which is exactly how it
    /// looked. Its surfaces are `#0A0A0A` and `#171717`; the marketing page's
    /// are `#051416` and `#111727`, close enough to read as a mistake rather
    /// than a choice. So the docs take shadcn's colours and the previews stop
    /// being visitors.
    ///
    /// The accent stays Crust's orange: shadcn's "primary" is a near-white,
    /// which says nothing about whose documentation this is.
    pub fn docs(dark: bool) -> Palette {
        if dark {
            Palette {
                background: Color(0xFF0A0A0A),
                surface: Color(0xFF111111),
                card: Color(0xFF171717),
                border: Color(0xFF262626),
                text: Color(0xFFFAFAFA),
                muted: Color(0xFFA1A1A1),
                accent: ACCENT_DARK,
                on_accent: Color(0xFF1A0A02),
                code_background: Color(0xFF111111),
                hero_top: Color(0xFF171717),
                hero_bottom: Color(0xFF0A0A0A),
                dark: true,
            }
        } else {
            Palette {
                background: Color(0xFFFFFFFF),
                surface: Color(0xFFFAFAFA),
                card: Color(0xFFFFFFFF),
                border: Color(0xFFE5E5E5),
                text: Color(0xFF0A0A0A),
                muted: Color(0xFF737373),
                accent: ACCENT,
                on_accent: Color(0xFFFFFFFF),
                code_background: Color(0xFFF5F5F5),
                hero_top: Color(0xFFFAFAFA),
                hero_bottom: Color(0xFFFFFFFF),
                dark: false,
            }
        }
    }

    pub fn of(dark: bool) -> Palette {
        if dark {
            Palette::dark()
        } else {
            Palette::light()
        }
    }
}

/// Crust's orange. The same one crustpack.store uses, so the two sites read as
/// one project.
pub const ACCENT: Color = Color(0xFFEA580C);

/// Lifted for dark mode: `#EA580C` on `#051416` is too dim to read as a link,
/// and a brand colour that cannot be read is not doing its job.
pub const ACCENT_DARK: Color = Color(0xFFFF8A3D);

/// The type scale. Swift's headings are large and tightly leaded; the body is
/// comfortable rather than dense.
pub struct Type;

impl Type {
    pub const HERO: f32 = 56.0;
    pub const HERO_SMALL: f32 = 36.0;
    pub const SECTION: f32 = 34.0;
    pub const HEADING: f32 = 22.0;
    pub const SUBHEAD: f32 = 20.0;
    pub const BODY: f32 = 17.0;
    pub const SMALL: f32 = 15.0;
    pub const CAPTION: f32 = 13.0;
    pub const CODE: f32 = 14.0;
}

/// The widest the content gets, and the gutter either side of it.
///
/// One number for the whole site, so the logo and the first line of every
/// section start at the same x. Getting this wrong is the most visible
/// mistake a page like this can make.
pub const PAGE_WIDTH: f32 = 1080.0;
pub const GUTTER: f32 = 24.0;

/// Below this the layout folds to one column.
pub const NARROW: f32 = 760.0;

impl Palette {
    /// Body text.
    pub fn body(&self) -> TextStyle {
        TextStyle::new().font_family("Inter").font_size(Type::BODY).color(self.text).height(1.6)
    }

    /// Text that should recede.
    pub fn muted_text(&self) -> TextStyle {
        TextStyle::new().font_family("Inter").font_size(Type::BODY).color(self.muted).height(1.6)
    }

    /// A heading, at whatever size.
    pub fn heading(&self, size: f32) -> TextStyle {
        TextStyle::new()
            .font_family("Inter")
            .font_size(size)
            .font_weight(FontWeight::W600)
            .color(self.text)
            // Large type needs tighter leading or it reads as separate lines
            // rather than one headline.
            .height(if size >= Type::SECTION { 1.15 } else { 1.3 })
    }

    /// Monospace, for a command or a fragment of code.
    pub fn mono(&self, size: f32) -> TextStyle {
        TextStyle::new().font_family("JetBrains Mono").font_size(size).color(self.text).height(1.65)
    }
}

/// The fonts the app draws with.
///
/// `#[crust::main]` does this for a real run, which is why this is only
/// compiled for tests. A widget test never calls
/// `main`, so a test that wants the bundled fonts rather than the system's
/// calls this itself.
#[cfg(test)]
pub fn load_fonts() {
    FontLoader::new("Inter")
        .add_font(include_bytes!("../assets/fonts/Inter-Regular.ttf").to_vec())
        .add_face(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").to_vec(), 600, false)
        .load();
    FontLoader::new("JetBrains Mono")
        .add_font(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").to_vec())
        .load();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels(colour: Color) -> [u8; 3] {
        [((colour.0 >> 16) & 0xFF) as u8, ((colour.0 >> 8) & 0xFF) as u8, (colour.0 & 0xFF) as u8]
    }

    #[test]
    fn both_themes_keep_text_apart_from_the_page() {
        // A palette whose text matches its background is a blank page. Cheap
        // to check, and exactly what a late colour tweak causes.
        for palette in [Palette::light(), Palette::dark()] {
            let name = if palette.dark { "dark" } else { "light" };
            for (what, colour) in
                [("text", palette.text), ("muted", palette.muted), ("accent", palette.accent)]
            {
                let difference: i32 = channels(colour)
                    .iter()
                    .zip(channels(palette.background))
                    .map(|(a, b)| (*a as i32 - b as i32).abs())
                    .sum();
                assert!(difference > 90, "{what} is too close to the background in {name} mode");
            }
        }
    }

    #[test]
    fn the_page_is_wide_enough_to_have_been_the_point() {
        // The number itself: the complaint that started it was a column of
        // text floating in the middle of a full-width header.
        assert!(PAGE_WIDTH >= 1000.0, "{PAGE_WIDTH} is the bug, not the fix");
    }
}
