//! Reading SVG path data, which is how a published icon set is used.

use crust::geometry::{Offset, Size};
use crust::testing::WidgetTester;
use crust::widgets::*;

/// How many pixels an icon actually covers, on a known background.
fn coverage(icon: IconData) -> usize {
    let mut tester = WidgetTester::with_size(
        ColoredBox::new(Color(0xFF00_0000), Center::new(Icon::new(icon).size(64.0).color(Color(0xFFFF_FFFF)))),
        Size::new(100.0, 100.0),
    );
    tester.pump();
    let mut lit = 0;
    for y in 0..100 {
        for x in 0..100 {
            if tester.pixel(Offset::new(x as f32, y as f32)).0 != 0xFF00_0000 {
                lit += 1;
            }
        }
    }
    lit
}

#[test]
fn a_square_from_path_data_covers_what_a_square_should() {
    // A 24x24 box drawn at 64px should cover about 64*64 pixels. Anything much
    // less means the parser dropped a command; much more means it is filling
    // outside its own bounds.
    let lit = coverage(IconData::svg("M0 0H24V24H0Z"));
    assert!((3600..=4200).contains(&lit), "a full square covered {lit} pixels, expected about 4096");
}

#[test]
fn relative_commands_land_in_the_same_place_as_absolute_ones() {
    let absolute = coverage(IconData::svg("M4 4H20V20H4Z"));
    let relative = coverage(IconData::svg("m4 4h16v16h-16z"));
    assert!(absolute > 1000, "the absolute form drew nothing");
    assert!(
        (absolute as i32 - relative as i32).abs() < 40,
        "absolute covered {absolute}, relative {relative} — they should agree"
    );
}

#[test]
fn an_arc_draws_a_round_shape_rather_than_a_box() {
    // Two arcs make a circle. Its area should be about pi/4 of the square that
    // contains it — which is how you tell an arc was understood and not
    // silently turned into a straight line.
    let circle = coverage(IconData::svg("M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z"));
    let square = coverage(IconData::svg("M2 2H22V22H2Z"));
    let ratio = circle as f32 / square as f32;
    assert!(
        (0.70..=0.85).contains(&ratio),
        "a circle covered {ratio:.2} of its box; a real circle is 0.785, a square would be 1.0"
    );
}

#[test]
fn curves_are_followed() {
    // A cubic bulging well outside the straight line between its ends.
    let curved = coverage(IconData::svg("M2 12C2 2 22 2 22 12Z"));
    let straight = coverage(IconData::svg("M2 12L22 12Z"));
    assert!(curved > straight + 500, "the curve covered {curved}, a straight line {straight}");
}

#[test]
fn malformed_data_gives_back_what_it_understood() {
    // An icon is decoration. Half a shape beats a panic mid-frame.
    let _ = coverage(IconData::svg("M4 4 H nonsense V 20 Z"));
    let _ = coverage(IconData::svg(""));
    let _ = coverage(IconData::svg("Q"));
    let partial = coverage(IconData::svg("M4 4H20V20H4Z garbage"));
    assert!(partial > 1000, "the part before the problem should still draw");
}

#[test]
fn a_real_logo_from_an_icon_set_draws() {
    // Simple Icons' Windows mark: four panes, so it should cover most of its
    // box but not all of it — there are gutters between them.
    let lit = coverage(IconData::svg(
        "M0 0h11.377v11.372H0Zm12.623 0H24v11.372H12.623ZM0 12.623h11.377V24H0Zm12.623 0H24V24H12.623",
    ));
    assert!((3000..=4100).contains(&lit), "the Windows mark covered {lit} pixels");
}
