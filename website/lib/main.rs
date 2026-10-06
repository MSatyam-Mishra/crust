//! crust.dev — the Crust framework's own site, built with Crust.
//!
//! There is no HTML here beyond the page that starts the WebAssembly. The nav
//! bar, the code samples and the cards are the same widgets an app on a phone
//! would use, drawn by the same engine. That is the argument the site is
//! making, so it would be a strange one to make in React.
//!
//!     cd website
//!     crust run              # in a window
//!     crust run -d chrome    # in a browser
//!     crust build web        # build/web/, ready to deploy
//!
//! The look follows [swift.org](https://www.swift.org): a dark teal-black
//! page, navy surfaces, Xcode's syntax colours, one warm accent. The palette
//! numbers came off its stylesheet — see [`theme`].

mod backdrop;
mod code;
mod docs;
mod logos;
mod marks;
mod preview;
mod motion;
mod sections;
mod theme;

use crust::widgets::*;
use theme::{Palette, Type, NARROW};

#[crust::main]
fn main() {
    // What shows wherever the app has not painted, which includes the
    // outermost pixel when the window is not a whole number of device pixels
    // across. Against the default white that reads as a one-pixel border drawn
    // around the page.
    crust::set_surface_color(theme::Palette::dark().background);
    // A phone reports a pixel ratio of 3, which is nine times the rasterising
    // work of 1 — and this renderer does it on the CPU for the whole surface
    // every frame. At 2 the page scrolls; at 3 it does not, and nobody can see
    // the difference at a phone's density.
    crust::set_max_pixel_ratio(2.0);
    run_app(Site);
}

struct Site;

/// Which page is showing. The site is small enough that this is the whole of
/// its routing — a browser tab cannot be deep-linked into it yet, because a
/// Crust web app cannot read or set the page's URL.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Home,
    Docs(docs::Section),
}

struct SiteState {
    route: Route,
    dark: bool,
    /// Scrolled to the top of "Start in about a minute" when the hero's
    /// button is pressed.
    scroll: ScrollController,
}

impl StatefulWidget for Site {
    type State = SiteState;
    fn create_state(&self) -> SiteState {
        // Dark is the one that looks like swift.org, so it is the one people
        // see first.
        SiteState { route: Route::Home, dark: true, scroll: ScrollController::new() }
    }
}

impl State for SiteState {
    type Widget = Site;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        // The documentation takes shadcn's own colours, because it is full of
        // live shadcn components and they looked pasted on to a page painted
        // in anything else.
        let palette = match self.route {
            Route::Home => Palette::of(self.dark),
            Route::Docs(_) => Palette::docs(self.dark),
        };
        let width = MediaQuery::of(context).size.width;

        let toggle = context.set_state_with(|s, _: ()| s.dark = !s.dark);
        let scroll = self.scroll.clone();
        // The hero's button jumps to the install instructions rather than
        // leaving the page: everything it would send someone to is here.
        let to_start = move || scroll.animate_to(scroll.max_scroll_extent(), std::time::Duration::from_millis(500), Curves::EASE_IN_OUT);

        // Changing page scrolls back to the top; arriving at a new page
        // already halfway down it is disorienting.
        let scroll_home = self.scroll.clone();
        let go = context.set_state_with(move |s, section: docs::Section| {
            s.route = Route::Docs(section);
            scroll_home.jump_to(0.0);
        });
        let home_scroll = self.scroll.clone();
        let home = context.set_state_with(move |s, _: ()| {
            s.route = Route::Home;
            home_scroll.jump_to(0.0);
        });

        let page: Vec<Widget> = match self.route {
            Route::Home => {
                let mut page = vec![sections::hero(&palette, width, to_start)];
                page.push(sections::pillars(&palette, width));
                page.extend(sections::features(&palette, width));
                page.push(sections::numbers(&palette, width));
                page.push(sections::platforms(&palette, width));
                page.push(sections::honest(&palette, width));
                page.push(sections::get_started(&palette, width));
                page.push(sections::footer(&palette));
                page
            }
            Route::Docs(section) => {
                vec![docs::page(section, &palette, width, go.clone()), sections::footer(&palette)]
            }
        };

        Container::new()
            .color(palette.background)
            .child(
                Column::new(children![
                    self.nav(&palette, width, toggle, go.clone(), home),
                    // A ListView rather than a scroll view around a column:
                    // it is the one that takes a controller, which is what
                    // lets the hero's button bring the install steps up.
                    Expanded::new(ListView::new(page).controller(self.scroll.clone())),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Stretch),
            )
            .into_widget()
    }
}

/// What the nav bar links to. Everything is a real destination; a nav item
/// that goes nowhere is worse than one that is not there.
const NAV: &[(&str, &str)] = &[
    ("Packages", "https://crustpack.store"),
    ("GitHub", "https://github.com/MSatyam-Mishra/crust"),
];

impl SiteState {
    fn nav(
        &self,
        palette: &Palette,
        width: f32,
        toggle: impl Fn(()) + Clone + 'static,
        go: impl Fn(docs::Section) + Clone + 'static,
        home: impl Fn(()) + Clone + 'static,
    ) -> Widget {
        let narrow = width < NARROW;
        let on_docs = matches!(self.route, Route::Docs(_));

        let mut row: Vec<Widget> = vec![logo(palette, home), Spacer::new().into_widget()];
        // Docs is a page here, not a link away — so it is a button that knows
        // whether it is the page you are already on.
        if !narrow {
            row.push(nav_item("Docs", on_docs, palette, move || go(docs::Section::Install)));
        }
        // On a phone the links would wrap under the logo and push the bar to
        // two lines, so they fold away and the source link carries the rest.
        if !narrow {
            for (label, url) in NAV {
                let url = url.to_string();
                row.push(nav_item(label, false, palette, move || {
                    crust::services::launch_url(&url);
                }));
            }
            row.push(SizedBox::new().width(8.0).into_widget());
        }
        row.push(theme_switch(palette, toggle));

        Column::new(children![
            Container::new()
                .color(palette.background)
                .padding(EdgeInsets::symmetric(14.0, 0.0))
                .child(sections::shell(Row::new(row).cross_axis_alignment(CrossAxisAlignment::Center))),
            sections::rule(palette),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
    }
}

/// One item in the nav bar. `active` fills it, so the page you are on is
/// never a guess.
fn nav_item(label: &str, active: bool, palette: &Palette, on_tap: impl Fn() + 'static) -> Widget {
    MouseRegion::new(
        GestureDetector::new(
            AnimatedContainer::new()
                .duration(std::time::Duration::from_millis(140))
                .curve(Curves::EASE_OUT)
                .padding(EdgeInsets::symmetric(6.0, 12.0))
                .decoration(
                    BoxDecoration::new()
                        .color(if active { palette.card } else { Color(0x0000_0000) })
                        .border_radius(BorderRadius::circular(8.0)),
                )
                .child(Text::new(label.to_string()).style(
                    palette
                        .body()
                        .font_size(Type::SMALL)
                        .color(if active { palette.accent } else { palette.text })
                        .height(1.2),
                )),
        )
        .on_tap(on_tap),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

fn logo(palette: &Palette, home: impl Fn(()) + Clone + 'static) -> Widget {
    let tree = Row::new(children![
        Container::new()
            .width(26.0)
            .height(26.0)
            .alignment(Alignment::CENTER)
            .decoration(
                BoxDecoration::new().color(palette.accent).border_radius(BorderRadius::circular(7.0)),
            )
            .child(Text::new("C").style(
                TextStyle::new()
                    .font_family("Inter")
                    .font_size(15.0)
                    .font_weight(FontWeight::W600)
                    .color(palette.on_accent)
                    .height(1.0),
            )),
        SizedBox::new().width(10.0),
        Text::new("Crust").style(
            palette.body().font_size(17.0).font_weight(FontWeight::W600).height(1.2),
        ),
    ])
    .main_axis_size(MainAxisSize::Min)
    .cross_axis_alignment(CrossAxisAlignment::Center);

    MouseRegion::new(GestureDetector::new(tree).on_tap(move || home(())))
        .cursor(MouseCursor::Click)
        .into_widget()
}

/// Light or dark, as a word rather than an icon — there is no icon font here
/// and a drawn sun would be more work than it is worth.
fn theme_switch(palette: &Palette, toggle: impl Fn(()) + Clone + 'static) -> Widget {
    MouseRegion::new(
        GestureDetector::new(
            Container::new()
                .padding(EdgeInsets::symmetric(7.0, 14.0))
                .decoration(
                    BoxDecoration::new()
                        .color(palette.card)
                        .border(Border::all(palette.border, 1.0))
                        .border_radius(BorderRadius::circular(999.0)),
                )
                .child(Text::new(if palette.dark { "Light" } else { "Dark" }).style(
                    palette.body().font_size(Type::CAPTION).height(1.2),
                )),
        )
        .on_tap(move || toggle(())),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

#[cfg(test)]
mod tests {
    //! The site as a whole: build it, pump it, read what reached the screen.
    //!
    //! Only what needs the real app is here. The syntax highlighter, one
    //! section's layout and the palette are tested beside the code they belong
    //! to — which is why nothing in this app is public.
    //!
    //! Two things shape what can be asserted. The page is a `ListView`, so only
    //! what is on screen gets built. And a headline wraps, so a check for a
    //! sentence joins the lines back together first.

    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    fn desktop() -> WidgetTester {
        theme::load_fonts();
        // The entrance animation means the first frame is an empty one, and
        // settling it re-shapes every glyph on a thousand frames. What these
        // check is the content and the layout, neither of which it changes.
        let mut tester = WidgetTester::with_size(Site, Size::new(1280.0, 900.0));
        tester.pump();
        tester
    }

    /// Everything on screen as one string, so a check does not depend on where
    /// a line happens to break.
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
        // difference matters, because the app works out its own width and
        // there is no MaterialApp here to tell it.
        theme::load_fonts();
        let mut tester = WidgetTester::with_size(Site, Size::new(420.0, 900.0));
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



}

#[cfg(test)]
mod bench {
    //! Not a test — a measurement, so "it feels slow" can be a number.
    //!
    //!     cargo test --release -- --ignored --nocapture frame_cost
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;
    use std::time::Instant;

    fn time_frames(size: Size, label: &str) {
        theme::load_fonts();
        let mut tester = WidgetTester::with_size(Site, size);
        tester.pump();

        // Scrolling is the case that matters: every frame relays out and
        // repaints whatever is on screen.
        let frames = 60;
        let started = Instant::now();
        for i in 0..frames {
            tester.scroll_at(Offset::new(size.width / 2.0, size.height / 2.0), -40.0);
            tester.pump();
            let _ = i;
        }
        let each = started.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        println!("{label:28} {each:6.2} ms/frame  ({:.0} fps)", 1000.0 / each);
    }

    /// The full page, with one section fading, against the same page still.
    ///
    /// This is the measurement that was missing: the earlier one scrolled a
    /// static page, and the framework-level one animated a section far smaller
    /// than this one. A code block here is one widget per token — several
    /// hundred of them — and that is what makes the difference.
    #[test]
    #[ignore = "a measurement, not a test"]
    fn animation_cost_on_the_real_page() {
        use crust::widgets::{Opacity, Tween, TweenAnimationBuilder};
        theme::load_fonts();
        let size = Size::new(1280.0, 900.0);
        println!();

        let mut still = WidgetTester::with_size(Site, size);
        still.pump();
        let started = Instant::now();
        for _ in 0..60 {
            still.pump_for(std::time::Duration::from_secs_f32(1.0 / 60.0));
        }
        println!("  whole page, still                      {:6.2} ms/frame", started.elapsed().as_secs_f64() * 1000.0 / 60.0);

        let palette = theme::Palette::dark();
        let docs = docs::page(docs::Section::Item(0), &palette, 1280.0, |_| ());
        let animated = TweenAnimationBuilder::new(
            Tween::new(0.4f32, 1.0),
            std::time::Duration::from_secs(30),
            move |_cx, v| Opacity::new(v, docs.clone()),
        );
        let mut moving = WidgetTester::with_size(animated, size);
        moving.pump();
        let started = Instant::now();
        for _ in 0..60 {
            moving.pump_for(std::time::Duration::from_secs_f32(1.0 / 60.0));
        }
        println!("  components page, fading                {:6.2} ms/frame", started.elapsed().as_secs_f64() * 1000.0 / 60.0);
    }

    /// During the hero's entrance, and after it. The scrolling benchmark
    /// averages the two and tells you neither.
    #[test]
    #[ignore = "a measurement, not a test"]
    fn during_and_after_the_entrance() {
        theme::load_fonts();
        println!();
        for (label, size) in [
            ("desktop 1280x900 @1x", Size::new(1280.0, 900.0)),
            ("phone 390x844 @2x", Size::new(780.0, 1688.0)),
        ] {
            let mut tester = WidgetTester::with_size(Site, size);
            tester.pump();

            let frame = std::time::Duration::from_secs_f32(1.0 / 60.0);
            let started = Instant::now();
            for _ in 0..30 {
                tester.pump_for(frame);
            }
            let during = started.elapsed().as_secs_f64() * 1000.0 / 30.0;

            // Past the end of the entrance.
            tester.pump_for(std::time::Duration::from_millis(900));
            let started = Instant::now();
            for _ in 0..30 {
                tester.pump_for(frame);
            }
            let after = started.elapsed().as_secs_f64() * 1000.0 / 30.0;

            println!("  {label:22} during {during:6.2} ms   after {after:6.2} ms");
        }
    }

    #[test]
    #[ignore = "a measurement, not a test"]
    fn frame_cost() {
        println!();
        time_frames(Size::new(390.0, 844.0), "phone (390x844 @1x)");
        time_frames(Size::new(780.0, 1688.0), "phone (390x844 @2x)");
        time_frames(Size::new(1170.0, 2532.0), "phone (390x844 @3x)");
        time_frames(Size::new(1280.0, 900.0), "desktop (1280x900 @1x)");
    }
}

#[cfg(test)]
mod liveness {
    //! Does the page ever go quiet?
    //!
    //! An animation that never finishes means the engine schedules a frame
    //! forever: full layout, full repaint, sixty times a second, for as long
    //! as the tab is open. That is a pegged CPU, not a slow page.
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    #[test]
    fn the_page_stops_animating_once_it_has_arrived() {
        theme::load_fonts();
        let mut tester = WidgetTester::with_size(Site, Size::new(1280.0, 900.0));

        // Panics if anything is still animating after ten seconds of virtual
        // time, which is exactly the failure being looked for.
        tester.pump_and_settle();
    }
}

#[cfg(test)]
mod why_it_hung {
    //! Animating a whole section measures as free in the framework
    //! (0.33 ms/frame against 0.32 still), yet this page would not settle.
    //! So the cost was not the animation — it was something about how it was
    //! used here. This narrows it down.
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;
    use std::time::Duration;

    fn animate<M: 'static>(child: impl IntoWidget<M>) -> Widget {
        let child = child.into_widget();
        TweenAnimationBuilder::new(Tween::new(0.4f32, 1.0), Duration::from_millis(520), move |_cx, v| {
            Opacity::new(v, child.clone())
        })
        .into_widget()
    }

    #[test]
    fn one_animated_section_settles() {
        theme::load_fonts();
        let palette = theme::Palette::dark();
        let mut tester = WidgetTester::with_size(
            ColoredBox::new(palette.background, animate(sections::pillars(&palette, 1000.0))),
            Size::new(1000.0, 900.0),
        );
        tester.pump_and_settle();
    }

    #[test]
    fn an_animated_section_inside_a_list_view_settles() {
        // The page is a ListView. A ListView builds its children as they come
        // into view — and if that rebuild recreates the animation, the
        // animation starts again, forever.
        theme::load_fonts();
        let palette = theme::Palette::dark();
        let list = ListView::new(vec![
            animate(sections::pillars(&palette, 1000.0)),
            animate(sections::platforms(&palette, 1000.0)),
        ]);
        let mut tester = WidgetTester::with_size(
            ColoredBox::new(palette.background, list),
            Size::new(1000.0, 900.0),
        );
        tester.pump_and_settle();
    }
}
