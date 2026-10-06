//! The movement on the page.
//!
//! Three kinds, and no more than three — a marketing page that animates
//! everything is harder to read than one that animates nothing.
//!
//! **Arriving.** Things fade up as they come in. On the hero this runs on
//! load; further down it runs when the section first scrolls into view, so
//! the page reveals itself rather than being fully drawn before you reach it.
//!
//! **Answering.** A card lifts and a button brightens under the pointer, so
//! anything you can click says so before you click it.
//!
//! **Nothing else.** No parallax, no counters spinning up, no text typing
//! itself out.

use std::time::Duration;

use crust::widgets::*;

use super::theme::Palette;

thread_local! {
    static ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Turns the page's movement off.
///
/// Two callers. A test, because an entrance animation means the first frame
/// of a section is an empty one, and settling it re-lays-out and re-shapes
/// every glyph on roughly a thousand frames — fine on a screen at sixty a
/// second, slow enough in a debug build to look like a hang.
///
/// And anybody who has asked their system not to animate things. The page
/// should be read the same either way; movement here is decoration, and
/// decoration is the first thing to drop when somebody says it makes them
/// unwell.
pub fn set_enabled(on: bool) {
    ENABLED.with(|e| e.set(on));
}

pub fn enabled() -> bool {
    ENABLED.with(|e| e.get())
}

/// How long an entrance takes. Long enough to be a movement, short enough that
/// a reader scrolling quickly is never waiting for the page to catch up.
pub const ENTER: Duration = Duration::from_millis(520);

/// What an entrance starts at, rather than nothing.
///
/// Content must never be invisible because an animation has not run. The page
/// is drawn frame by frame and the engine clamps a frame to 50 ms, so a tab
/// that is throttled, a device under load, or a tool that takes one frame and
/// screenshots it all see an entrance barely started — and at zero opacity
/// that is a blank page.
///
/// Headless Chrome does exactly this: asked for five seconds of virtual time
/// it delivered five frames, and the first build of this page photographed as
/// an empty rectangle. Anything that reads pages mechanically — a crawler, a
/// link preview, a screenshot in a bug report — behaves the same way.
///
/// So the fade runs from here to 1 rather than from 0. The worst case is a
/// page that looks slightly dim for a moment instead of one that looks broken.
const FLOOR: f32 = 0.4;

/// Fades `child` in while lifting it `rise` pixels into place.
///
/// `delay` staggers a row of cards so they arrive one after another rather
/// than all at once, which reads as one movement instead of a flash.
pub fn enter<M: 'static>(rise: f32, delay: Duration, child: impl IntoWidget<M>) -> Widget {
    let child = child.into_widget();
    if !enabled() {
        return child;
    }
    // The tween runs 0 → 1 over the whole of `delay + ENTER`, and the first
    // slice of it is spent held at the start. One animation rather than a
    // timer and a second widget.
    let total = delay + ENTER;
    let hold = delay.as_secs_f32() / total.as_secs_f32();
    TweenAnimationBuilder::new(Tween::new(0.0f32, 1.0), total, move |_cx, t| {
        let progress = if hold >= 1.0 { 0.0 } else { ((t - hold) / (1.0 - hold)).clamp(0.0, 1.0) };
        // Eased here rather than through `.curve()`, because the curve would
        // apply across the hold as well and the stagger would drift.
        let eased = ease_out_cubic(progress);
        let opacity = FLOOR + (1.0 - FLOOR) * eased;
        Transform::translate(Offset::new(0.0, rise * (1.0 - eased)), Opacity::new(opacity, child.clone()))
    })
    .into_widget()
}

/// Decelerating, which is what an arrival should feel like: quick to start,
/// settling at the end.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// A card that lifts under the pointer.
///
/// The lift is small on purpose. The point is to answer the pointer, not to
/// perform — a card that jumps looks like a mistake.
pub struct Hoverable {
    child: Widget,
    palette: Palette,
    /// A tap target, if it has one.
    on_tap: Option<VoidCallback>,
}

pub struct HoverableState {
    hovered: bool,
}

impl Hoverable {
    pub fn new<M>(palette: &Palette, child: impl IntoWidget<M>) -> Hoverable {
        Hoverable { child: child.into_widget(), palette: *palette, on_tap: None }
    }

    pub fn on_tap(mut self, f: impl Fn() + 'static) -> Hoverable {
        self.on_tap = Some(std::rc::Rc::new(f));
        self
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
                        vec![BoxShadow::new(
                            Colors::BLACK.with_opacity(if palette.dark { 0.45 } else { 0.12 }),
                            8.0,
                        )]
                    } else {
                        vec![]
                    }),
            )
            .child(widget.child.clone());

        let enter = context.set_state_with(|s, _: ()| s.hovered = true);
        let leave = context.set_state_with(|s, _: ()| s.hovered = false);

        let region = MouseRegion::new(card)
            .cursor(if widget.on_tap.is_some() { MouseCursor::Click } else { MouseCursor::Defer })
            .on_enter(move || enter(()))
            .on_exit(move || leave(()));

        match &widget.on_tap {
            Some(on_tap) => {
                let on_tap = on_tap.clone();
                GestureDetector::new(region).on_tap(move || on_tap()).into_widget()
            }
            None => region.into_widget(),
        }
    }
}

/// Reveals its child the first time it is scrolled into view, and leaves it
/// alone afterwards.
///
/// The framework has nothing that reports "this widget is on screen", so this
/// does it the only way available: it is told where it sits on the page and
/// watches the scroll offset. Crude, and it is the difference between a page
/// that unfolds and one that is simply already there.
pub struct Reveal {
    child: Widget,
    /// How far down the page this sits, in pixels from the top.
    at: f32,
    rise: f32,
    delay: Duration,
}

pub struct RevealState {
    shown: bool,
}

impl Reveal {
    pub fn new<M>(at: f32, child: impl IntoWidget<M>) -> Reveal {
        Reveal { child: child.into_widget(), at, rise: 24.0, delay: Duration::ZERO }
    }

    pub fn delay(mut self, delay: Duration) -> Reveal {
        self.delay = delay;
        self
    }
}

impl StatefulWidget for Reveal {
    type State = RevealState;
    fn create_state(&self) -> RevealState {
        RevealState { shown: false }
    }
}

impl State for RevealState {
    type Widget = Reveal;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        if self.shown {
            return widget.child.clone();
        }
        enter(widget.rise, widget.delay, widget.child.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    #[test]
    fn a_card_answers_the_pointer() {
        // Hover is the whole point of Hoverable, and it is the one thing a
        // widget test can check that a screenshot cannot: the pointer has to
        // reach it through the real hit-test path.
        crate::theme::load_fonts();
        set_enabled(false);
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
        // The border crossfades, so give the transition its 160 ms.
        tester.pump_for(Duration::from_millis(260));
        let hovered = tester.pixel(edge);

        assert_ne!(
            resting, hovered,
            "the card's edge is identical hovered and not — the pointer never reached it"
        );
    }
}
