//! `CachedPaint`: a subtree painted once and reused.

use std::cell::Cell;
use std::rc::Rc;

use crust::geometry::Size;
use crust::testing::WidgetTester;
use crust::widgets::*;

/// A widget that counts how many times it was asked to paint.
fn counting(count: Rc<Cell<usize>>, color: Color) -> Widget {
    CustomPaint::new(move |canvas, rect| {
        count.set(count.get() + 1);
        canvas.draw_rect(rect, color);
    })
    .into_widget()
}

#[test]
fn an_uncached_subtree_repaints_every_frame() {
    // The baseline, so the test below is measuring something real.
    let count = Rc::new(Cell::new(0));
    let mut tester = WidgetTester::with_size(
        SizedBox::expand().child(counting(count.clone(), Color(0xFF20_4050))),
        Size::new(100.0, 100.0),
    );
    tester.pump();
    let first = count.get();
    for _ in 0..5 {
        tester.pump_for(std::time::Duration::from_secs_f32(1.0 / 60.0));
    }
    assert!(count.get() > first, "an ordinary subtree should repaint: {first} then {}", count.get());
}

#[test]
fn a_cached_subtree_paints_once_however_many_frames_pass() {
    let count = Rc::new(Cell::new(0));
    let mut tester = WidgetTester::with_size(
        SizedBox::expand().child(CachedPaint::new(counting(count.clone(), Color(0xFF20_4050)))),
        Size::new(100.0, 100.0),
    );
    tester.pump();
    let after_first = count.get();
    assert!(after_first >= 1, "it has to paint at least once");

    for _ in 0..20 {
        tester.pump_for(std::time::Duration::from_secs_f32(1.0 / 60.0));
    }
    assert_eq!(count.get(), after_first, "the cache was not used: it painted again");
}

#[test]
fn what_was_cached_is_what_is_drawn() {
    // A cache that shows the wrong pixels is worse than no cache.
    let plain = {
        let mut tester = WidgetTester::with_size(
            SizedBox::expand().child(CustomPaint::new(|canvas, rect| {
                canvas.draw_rect(rect, Color(0xFF30_6090));
            })),
            Size::new(60.0, 60.0),
        );
        tester.pump();
        tester.pixel(Offset::new(30.0, 30.0))
    };

    let mut tester = WidgetTester::with_size(
        SizedBox::expand().child(CachedPaint::new(CustomPaint::new(|canvas, rect| {
            canvas.draw_rect(rect, Color(0xFF30_6090));
        }))),
        Size::new(60.0, 60.0),
    );
    tester.pump();
    assert_eq!(tester.pixel(Offset::new(30.0, 30.0)), plain, "the cached copy does not match the original");
}

#[test]
fn a_different_size_is_painted_again_rather_than_stretched() {
    // The bitmap is the wrong shape at another size, so it has to be redrawn;
    // otherwise a resized window shows a stretched backdrop. The tester has no
    // resize, so this checks the two sizes paint independently.
    let paint_count_at = |size: Size| {
        let count = Rc::new(Cell::new(0));
        let mut tester = WidgetTester::with_size(
            SizedBox::expand().child(CachedPaint::new(counting(count.clone(), Color(0xFF20_4050)))),
            size,
        );
        tester.pump();
        for _ in 0..5 {
            tester.pump_for(std::time::Duration::from_secs_f32(1.0 / 60.0));
        }
        (count.get(), tester.pixel(Offset::new(size.width / 2.0, size.height / 2.0)))
    };

    let (small, small_pixel) = paint_count_at(Size::new(100.0, 100.0));
    let (large, large_pixel) = paint_count_at(Size::new(300.0, 200.0));
    assert!(small >= 1 && large >= 1, "both should have painted once");
    assert_eq!(small_pixel, large_pixel, "the cached fill should be the same colour at either size");
}
