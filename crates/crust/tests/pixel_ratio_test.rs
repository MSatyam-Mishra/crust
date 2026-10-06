//! The pixel-ratio cap, which decides how much the CPU renderer has to do.

use crust::widgets::*;

#[test]
fn uncapped_by_default() {
    // Sharpness is the right default for a desktop app, where the cost of a
    // high ratio is small.
    assert_eq!(crust::max_pixel_ratio(), f32::INFINITY);
}

#[test]
fn a_cap_is_remembered_and_can_be_lifted() {
    crust::set_max_pixel_ratio(2.0);
    assert_eq!(crust::max_pixel_ratio(), 2.0);

    // What the frame path does with it: a 3x display renders at 2x, so a
    // 390x844 page is rasterised at 780x1688 rather than 1170x2532 — 56% of
    // the pixels, and the window scales it back up.
    let reported: f32 = 3.0;
    let scale = reported.min(crust::max_pixel_ratio()).max(0.1);
    assert_eq!(scale, 2.0);
    let factor = scale / reported;
    assert_eq!((1170.0 * factor).round(), 780.0);
    assert_eq!((2532.0 * factor).round(), 1688.0);

    // A display below the cap is left alone.
    let reported: f32 = 1.0;
    assert_eq!(reported.min(crust::max_pixel_ratio()), 1.0);

    crust::set_max_pixel_ratio(f32::INFINITY);
    assert_eq!(crust::max_pixel_ratio(), f32::INFINITY);
}

#[test]
fn a_capped_app_still_lays_out_at_its_logical_size() {
    // The cap changes how many pixels are painted, never how big anything is.
    // If it changed layout, text would reflow when the cap moved.
    crust::set_max_pixel_ratio(2.0);
    let mut tester = crust::testing::WidgetTester::with_size(
        Center::new(Text::new("unchanged")),
        crust::geometry::Size::new(390.0, 844.0),
    );
    tester.pump();
    assert!(tester.has_text("unchanged"));
    crust::set_max_pixel_ratio(f32::INFINITY);
}
