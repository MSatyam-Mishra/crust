//! The site as a whole: build it, pump it, read what reached the screen.
//!
//! Only the things that need the real app are here. Everything that can be
//! checked on its own — the syntax highlighter, one section's layout, the
//! palette — is tested beside the code it belongs to, which is why none of the
//! app's modules have to be public.
//!
//! Two things shape what can be asserted. The page is a `ListView`, so only
//! what is on screen gets built. And a headline wraps, so a check for a
//! sentence joins the lines back together first.

#[path = "../lib/main.rs"]
#[allow(dead_code, unused_attributes)]
mod app;

use crust::geometry::Size;
use crust::testing::WidgetTester;
use crust::widgets::*;

/// The fonts the app bundles. `#[crust::main]` registers them for a real run,
/// and a widget test never runs `main` — so a test that wants the real type
/// rather than the system's registers them itself.
fn load_fonts() {
    FontLoader::new("Inter")
        .add_font(include_bytes!("../assets/fonts/Inter-Regular.ttf").to_vec())
        .add_face(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").to_vec(), 600, false)
        .load();
    FontLoader::new("JetBrains Mono")
        .add_font(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").to_vec())
        .load();
}

fn desktop() -> WidgetTester {
    load_fonts();
    let mut tester = WidgetTester::with_size(app::Site, Size::new(1280.0, 900.0));
    tester.pump();
    tester
}

/// Everything on screen as one string, so a check does not depend on where a
/// line happens to break.
fn prose(tester: &WidgetTester) -> String {
    tester.texts().join(" ")
}

#[test]
fn the_page_says_what_crust_is_before_anything_else() {
    let tester = desktop();
    let said = prose(&tester);
    assert!(said.contains("Crust is a fast, portable UI framework"), "{said}");
    assert!(said.contains("One codebase. Six platforms. Its own renderer."), "{said}");
}

#[test]
fn the_first_screen_shows_how_to_start() {
    // Somebody convinced by the headline should not have to hunt for the
    // command. It is in the hero, above the fold, beside the buttons.
    let tester = desktop();
    assert!(prose(&tester).contains("crust create my_app"), "{:?}", tester.texts());
    assert!(tester.has_text("Get started"));
}

#[test]
fn the_nav_goes_to_real_places() {
    let tester = desktop();
    for item in ["Docs", "Packages", "GitHub"] {
        assert!(tester.has_text(item), "{item} is missing: {:?}", tester.texts());
    }
}

#[test]
fn nothing_runs_off_the_side_of_a_phone() {
    // The whole app at phone width, not a section handed a width — the
    // difference matters, because the app has to work out its own width and
    // there is no MaterialApp here to tell it.
    load_fonts();
    let mut tester = WidgetTester::with_size(app::Site, Size::new(420.0, 900.0));
    tester.pump();

    // Every piece of text that reached the screen, not a chosen few: an
    // overflow shows up wherever it shows up.
    let mut over: Vec<(String, f32)> = Vec::new();
    for text in tester.texts() {
        if let Some(rect) = tester.find_text(&text) {
            if rect.right() > 420.5 {
                over.push((text, rect.right()));
            }
        }
    }
    assert!(over.is_empty(), "these run past the right edge of a 420-wide screen: {over:?}");
}
