//! The movement on the page.
//!
//! There used to be entrance animations here — sections fading up as you
//! reached them, cards arriving one after another. They are gone, and the
//! reason is worth writing down because it applies to any Crust app.
//!
//! **Animating a whole section costs a full relayout of it, every frame.**
//! Crust rebuilds a widget's subtree when an animated value above it changes,
//! and a page section is hundreds of widgets and a few thousand glyphs. Run
//! several staggered at once and the page has no cheap frame for the whole
//! entrance. On a software renderer at a phone's pixel ratio that is not a
//! slow animation — it is a page that will not scroll and a hot fan.
//!
//! What is left animates a *small* subtree, and only while you are pointing at
//! it: a card under the pointer, a nav item, a sidebar row. A handful of
//! widgets each.
//!
//! If entrances come back they need either an opacity that repaints without
//! rebuilding, or the GPU backend. Not a longer stagger.

use std::time::Duration;

use crust::widgets::*;

use super::theme::Palette;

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
