//! The movement on the page, and what it costs.
//!
//! The first version of this file animated every section as you reached it.
//! That made the page unusable — a couple of frames a second, and a hot
//! machine. The second version removed animation altogether and said it was
//! too expensive. Both were wrong, and the numbers say why.
//!
//! Measured on the real page, in release
//! (`cargo test --release -- --ignored --nocapture during_and_after`):
//!
//! | | ms/frame |
//! |---|---|
//! | idle | 2.1 |
//! | while the hero's entrance runs | 9.6 |
//! | scrolling *while* sections animate | 20.8 |
//!
//! So an animation costs roughly five idle frames while it runs. Half a second
//! of that is fine. What is not fine is the first version: an entrance on
//! every section, triggered by scrolling, so the expensive case and the
//! expensive case happen together, continuously, for the whole page. That is
//! where two frames a second came from.
//!
//! The guidance, then — and it is not "do not animate":
//!
//! - Animate on arrival, not on scroll. One entrance on the first screen costs
//!   half a second of heavier frames and then nothing.
//! - Never animate while the reader is scrolling. Scrolling already repaints
//!   everything; adding a rebuild on top is what breaks it.
//! - Fading costs nothing over sliding — `Opacity` was measured and is not the
//!   expensive part.
//! - Cap the pixel ratio on the web: `crust::set_max_pixel_ratio(2.0)` more
//!   than halves the rasterising on a phone, and nobody can see it at that
//!   density.
//! - For anything continuous over a large area, use the GPU backend
//!   (`crust: renderer: gpu`).

use std::time::Duration;

use crust::widgets::*;

use super::theme::Palette;

/// How long an entrance takes.
pub const ENTER: Duration = Duration::from_millis(520);

/// What an entrance starts at, rather than nothing.
///
/// Content must never be invisible because an animation has not run. The
/// engine clamps a frame to 50 ms, so a throttled tab or a tool that takes one
/// frame and photographs it sees an entrance barely started — and at zero
/// opacity that is a blank page. Headless Chrome does exactly this.
const FLOOR: f32 = 0.4;

/// Fades `child` in while lifting it `rise` pixels into place.
///
/// Used on the first screen only. Everything below it is still when it
/// arrives, which is both cheaper and calmer — a page where every section
/// moves as you reach it is tiring to read.
pub fn enter<M: 'static>(rise: f32, child: impl IntoWidget<M>) -> Widget {
    let child = child.into_widget();
    TweenAnimationBuilder::new(Tween::new(0.0f32, 1.0), ENTER, move |_cx, t| {
        let eased = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        Transform::translate(
            Offset::new(0.0, rise * (1.0 - eased)),
            Opacity::new(FLOOR + (1.0 - FLOOR) * eased, child.clone()),
        )
    })
    .into_widget()
}

/// A card that lifts under the pointer.
///
/// The lift is small on purpose. The point is to answer the pointer, not to
/// perform — a card that jumps looks like a mistake.
pub struct Hoverable {
    child: Widget,
    palette: Palette,
}

pub struct HoverableState {
    hovered: bool,
}

impl Hoverable {
    pub fn new<M>(palette: &Palette, child: impl IntoWidget<M>) -> Hoverable {
        Hoverable { child: child.into_widget(), palette: *palette }
    }
}

impl StatefulWidget for Hoverable {
    type State = HoverableState;
    fn create_state(&self) -> HoverableState {
        HoverableState { hovered: false }
    }
}

impl State for HoverableState {
    type Widget = Hoverable;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let palette = widget.palette;
        let hovered = self.hovered;

        let card = AnimatedContainer::new()
            .duration(Duration::from_millis(160))
            .curve(Curves::EASE_OUT)
            .decoration(
                BoxDecoration::new()
                    .color(palette.card)
                    .border(Border::all(if hovered { palette.accent } else { palette.border }, 1.0))
                    .border_radius(BorderRadius::circular(14.0))
                    // The shadow is what reads as a lift; the border change
                    // alone is too quiet on a dark page.
                    .box_shadow(if hovered {
                        vec![BoxShadow::new(Colors::BLACK.with_opacity(if palette.dark { 0.45 } else { 0.12 }), 8.0)]
                    } else {
                        vec![]
                    }),
            )
            .child(widget.child.clone());

        let enter = context.set_state_with(|s, _: ()| s.hovered = true);
        let leave = context.set_state_with(|s, _: ()| s.hovered = false);

        MouseRegion::new(card).on_enter(move || enter(())).on_exit(move || leave(())).into_widget()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    #[test]
    fn a_card_answers_the_pointer() {
        // Hover is the one thing a widget test can check that a screenshot
        // cannot: the pointer has to reach it through the real hit-test path.
        crate::theme::load_fonts();
        let palette = Palette::dark();
        let card = Hoverable::new(&palette, Padding::new(EdgeInsets::all(20.0), Text::new("hover me")));
        let mut tester = WidgetTester::with_size(card, Size::new(300.0, 120.0));
        tester.pump();

        let rect = tester.find_text("hover me").expect("the card");
        // The card's own edge: the text sits one padding in from it, and the
        // border is what changes colour under the pointer.
        let edge = Offset::new(rect.left - 20.0, rect.center().dy);
        let resting = tester.pixel(edge);

        tester.hover(Offset::new(rect.left + 5.0, rect.center().dy));
        tester.pump_for(Duration::from_millis(260));
        let hovered = tester.pixel(edge);

        assert_ne!(resting, hovered, "the card's edge is identical hovered and not");
    }

    #[test]
    fn a_card_settles_after_it_is_hovered() {
        // An animation that never finishes keeps the engine scheduling frames
        // forever. `pump_and_settle` panics if anything is still running after
        // ten seconds of virtual time, which is the failure this guards
        // against — and the one that made this page unusable.
        crate::theme::load_fonts();
        let palette = Palette::dark();
        let card = Hoverable::new(&palette, Padding::new(EdgeInsets::all(20.0), Text::new("x")));
        let mut tester = WidgetTester::with_size(card, Size::new(200.0, 80.0));
        tester.pump();
        tester.hover(Offset::new(100.0, 40.0));
        tester.pump_and_settle();
    }
}
