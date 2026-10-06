//! What does animating actually cost?
//!
//! Someone building with Crust will animate things. If that is inherently
//! slow, saying "do not animate" is not advice, it is an apology — so this
//! measures the three ways of doing it against the same tree.
//!
//!     cargo test --release --test animation_cost_test -- --ignored --nocapture

use std::time::Instant;

use crust::geometry::Size;
use crust::testing::WidgetTester;
use crust::widgets::*;

/// Something with enough in it to be worth laying out: a column of cards,
/// each with a few lines of text, which is what a page section looks like.
fn section() -> Widget {
    let cards: Vec<Widget> = (0..12)
        .map(|i| {
            Container::new()
                .padding(EdgeInsets::all(16.0))
                .child(
                    Column::new(children![
                        Text::new(format!("Card number {i}")),
                        Text::new("A line of supporting text that has to be laid out and shaped."),
                        Text::new("And a second one, because one is never how it goes."),
                    ])
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .main_axis_size(MainAxisSize::Min),
                )
                .into_widget()
        })
        .collect();
    Column::new(cards).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget()
}

fn time(label: &str, mut tester: WidgetTester, frames: u32) {
    // One pump first, so the cost measured is steady-state rather than the
    // first layout of everything.
    tester.pump();
    let started = Instant::now();
    for _ in 0..frames {
        tester.pump_for(std::time::Duration::from_secs_f32(1.0 / 60.0));
    }
    let each = started.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    println!("  {label:38} {each:6.2} ms/frame");
}

#[test]
#[ignore = "a measurement, not a test"]
fn what_animation_costs() {
    let size = Size::new(900.0, 1400.0);
    println!();

    time("still (nothing animating)", WidgetTester::with_size(section(), size), 60);

    // Opacity that stays visible the whole way, so the cost measured is a real
    // frame and not a subtree the painter skipped for being invisible.
    let animated = TweenAnimationBuilder::new(
        Tween::new(0.8f32, 1.0),
        std::time::Duration::from_secs(30),
        |_cx, v| Opacity::new(v, section()),
    );
    time("animated opacity over the whole section", WidgetTester::with_size(animated, size), 60);

    // The same animation over one line, with the section static beside it.
    let animated = Column::new(children![
        TweenAnimationBuilder::new(
            Tween::new(0.8f32, 1.0),
            std::time::Duration::from_secs(30),
            |_cx, v| Opacity::new(v, Text::new("only this fades")),
        ),
        section(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .main_axis_size(MainAxisSize::Min);
    time("animated opacity over one line", WidgetTester::with_size(animated, size), 60);

    // Four at once, which is what a staggered entrance does.
    let mut rows: Vec<Widget> = Vec::new();
    for _ in 0..4 {
        rows.push(
            TweenAnimationBuilder::new(
                Tween::new(0.8f32, 1.0),
                std::time::Duration::from_secs(30),
                |_cx, v| Opacity::new(v, section()),
            )
            .into_widget(),
        );
    }
    let staggered = Column::new(rows).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min);
    time("four sections animating at once", WidgetTester::with_size(staggered, size), 60);
}

/// The finding that explains the rest: animating anything rebuilds everything.
///
/// `mark_needs_build()` sets one global flag — there is no per-element dirty
/// tracking — so a frame rebuilds the whole tree whatever asked for it. The
/// cost of an animation is therefore the cost of the *page*, not of the thing
/// being animated.
///
/// That is why a fade over one line of text costs the same as a fade over
/// everything, and why a big page is expensive to animate at all.
#[test]
#[ignore = "a measurement, not a test"]
fn an_animation_costs_the_whole_tree() {
    let size = Size::new(900.0, 1400.0);
    println!();

    // Eight sections: a page, rather than a component.
    let big = || {
        let mut rows: Vec<Widget> = Vec::new();
        for _ in 0..8 {
            rows.push(section());
        }
        Column::new(rows).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min)
    };

    time("eight sections, still", WidgetTester::with_size(big(), size), 60);

    // One word fading, with the eight sections sitting static beside it. If
    // rebuilds were scoped to what changed, this would cost the same as still.
    let one_word = TweenAnimationBuilder::new(
        Tween::new(0.8f32, 1.0),
        std::time::Duration::from_secs(30),
        |_cx, v| Opacity::new(v, Text::new("fading")),
    );
    let mixed = Column::new(children![one_word, big()])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min);
    time("eight sections + one word fading", WidgetTester::with_size(mixed, size), 60);
}
