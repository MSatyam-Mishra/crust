//! The gallery builds, and every section of it reaches the screen.

#[path = "../lib/main.rs"]
#[allow(dead_code, unused_attributes)]
mod app;

use crust::geometry::Size;
use crust::testing::WidgetTester;

#[test]
fn every_section_is_on_screen() {
    let mut tester = WidgetTester::with_size(app::Gallery, Size::new(1000.0, 900.0));
    tester.pump();
    for text in [
        "shadcn/ui, drawn by Crust",
        "Primary",
        "Outline",
        "Login",
        "m@example.com",
        "Remember me",
        "Your message",
        "Type your message here. Enter starts a new line.",
        "Sign in",
        "Invoice",
        "INV001",
        "Invoice",
        "Account",
        "Storage",
        "Email notifications",
    ] {
        assert!(tester.has_text(text), "{text} is missing: {:?}", tester.texts());
    }
}

#[test]
fn signing_in_reports_who() {
    let mut tester = WidgetTester::with_size(app::Gallery, Size::new(1000.0, 900.0));
    tester.pump();
    let field = tester.find_text("m@example.com").expect("the email field");
    tester.tap_at(field.center());
    tester.enter_text("ada@example.com");
    tester.tap_text("Sign in");
    assert!(tester.has_text("Welcome back, ada@example.com."), "texts: {:?}", tester.texts());
}

#[test]
fn the_switch_in_the_corner_changes_the_theme() {
    let mut tester = WidgetTester::with_size(app::Gallery, Size::new(1000.0, 900.0));
    tester.pump();
    let corner = crust::geometry::Offset::new(8.0, 8.0);
    assert_eq!(tester.pixel(corner), crust::color::Color(0xFFFFFFFF), "it starts light");

    tester.tap_text("Dark");
    // Not `pump_and_settle`: the skeletons pulse for as long as they are on
    // screen, so there is never a frame with nothing animating.
    tester.pump_for(std::time::Duration::from_millis(50));
    assert_eq!(tester.pixel(corner), crust::color::Color(0xFF0A0A0A), "and the whole page follows the switch");
}

#[test]
fn the_textarea_takes_a_new_line() {
    let mut tester = WidgetTester::with_size(app::Gallery, Size::new(1000.0, 900.0));
    tester.pump();
    let area = tester.find_text("Type your message here. Enter starts a new line.").expect("the text area");
    tester.tap_at(area.center());
    tester.enter_text("first");
    tester.send_key(crust::input::LogicalKey::Enter);
    tester.enter_text("second");
    assert!(tester.has_text("first") && tester.has_text("second"), "two lines: {:?}", tester.texts());
}

/// Writes the two pictures in the package's README. Kept as a test so they
/// cannot drift from what the gallery actually renders.
#[test]
fn gallery_screenshots() {
    for (name, dark) in [("light", false), ("dark", true)] {
        let mut tester = WidgetTester::with_size(app::Gallery, Size::new(1060.0, 940.0));
        tester.pump();
        if dark {
            tester.tap_text("Dark");
            tester.pump_for(std::time::Duration::from_millis(50));
        }
        tester.screenshot(format!("../doc/gallery-{name}.png")).expect("the screenshot is written");
    }
}
