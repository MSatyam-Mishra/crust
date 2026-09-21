//! What a clip keeps out.
//!
//! A frame only draws the clip out when something actually crosses its edge,
//! which is what makes painting cheap — so these check the edge really is held
//! for every kind of drawing there is.

use crust::material::*;
use crust::testing::WidgetTester;

const RED: Color = Color(0xFFFF_0000);

/// A pixel nothing was painted on: the window's own background.
fn is_background(color: Color) -> bool {
    color != RED
}

fn tester(child: Widget) -> WidgetTester {
    let mut tester = WidgetTester::with_size(
        Container::new().color(Colors::WHITE).child(Align::new(Alignment::TOP_LEFT, child)).into_widget(),
        Size::new(200.0, 200.0),
    );
    tester.pump();
    tester.repaint();
    tester
}

#[test]
fn a_rectangular_clip_holds_what_overflows_it() {
    // A red rectangle painted ten times the size of the 50×50 clip it is in.
    let tester = tester(
        ClipRect::new(SizedBox::new().width(50.0).height(50.0).child(CustomPaint::new(
            |canvas: &mut Canvas, _rect: Rect| {
                canvas.draw_rect(Rect::from_ltwh(0.0, 0.0, 500.0, 500.0), RED);
            },
        )))
        .into_widget(),
    );
    assert_eq!(tester.pixel(Offset::new(25.0, 25.0)), RED, "inside the clip is painted");
    assert!(is_background(tester.pixel(Offset::new(75.0, 25.0))), "past the right edge is not");
    assert!(is_background(tester.pixel(Offset::new(25.0, 75.0))), "past the bottom edge is not");
}

#[test]
fn a_rounded_clip_rounds_the_corners_off() {
    let tester = tester(
        ClipRRect::new(SizedBox::new().width(100.0).height(100.0).child(
            Container::new().width(500.0).height(500.0).color(RED),
        ))
        .border_radius(BorderRadius::circular(20.0))
        .into_widget(),
    );
    assert_eq!(tester.pixel(Offset::new(50.0, 50.0)), RED, "the middle is painted");
    assert!(is_background(tester.pixel(Offset::new(1.0, 1.0))), "the corner is rounded off");
    assert!(is_background(tester.pixel(Offset::new(150.0, 50.0))), "and the overflow is held");
}

#[test]
fn a_clip_holds_text_as_well() {
    let tester = tester(
        ClipRect::new(SizedBox::new().width(40.0).height(40.0).child(
            Text::new("WWWWWWWWWWWWWWWWWWWW").style(TextStyle::new().font_size(40.0).color(RED)),
        ))
        .into_widget(),
    );
    assert!(is_background(tester.pixel(Offset::new(120.0, 20.0))), "text past the edge is held");
}

#[test]
fn a_clip_holds_a_circle_and_a_line() {
    let tester = tester(
        ClipRect::new(SizedBox::new().width(40.0).height(40.0).child(CustomPaint::new(
            |canvas: &mut Canvas, rect: Rect| {
                canvas.draw_circle(Offset::new(rect.right(), rect.bottom()), 60.0, RED);
                canvas.draw_line(Offset::ZERO, Offset::new(300.0, 300.0), RED, 8.0);
            },
        )))
        .into_widget(),
    );
    assert!(is_background(tester.pixel(Offset::new(80.0, 80.0))), "a shape past the edge is held");
}
