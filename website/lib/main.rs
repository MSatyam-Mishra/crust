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

pub mod code;
pub mod sections;
pub mod theme;

use crust::widgets::*;
use theme::{Palette, Type, NARROW};

#[crust::main]
fn main() {
    run_app(Site);
}

pub struct Site;

pub struct SiteState {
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
        SiteState { dark: true, scroll: ScrollController::new() }
    }
}

impl State for SiteState {
    type Widget = Site;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let palette = Palette::of(self.dark);
        let width = MediaQuery::of(context).size.width;

        let toggle = context.set_state_with(|s, _: ()| s.dark = !s.dark);
        let scroll = self.scroll.clone();
        // The hero's button jumps to the install instructions rather than
        // leaving the page: everything it would send someone to is here.
        let to_start = move || scroll.animate_to(scroll.max_scroll_extent(), std::time::Duration::from_millis(500), Curves::EASE_IN_OUT);

        let mut page: Vec<Widget> = vec![sections::hero(&palette, width, to_start)];
        page.push(sections::pillars(&palette, width));
        page.extend(sections::features(&palette, width));
        page.push(sections::platforms(&palette, width));
        page.push(sections::get_started(&palette, width));
        page.push(sections::footer(&palette));

        Container::new()
            .color(palette.background)
            .child(
                Column::new(children![
                    self.nav(&palette, width, toggle),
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
    ("Docs", "https://github.com/MSatyam-Mishra/crust/blob/master/skills/crust/SKILL.md"),
    ("Packages", "https://crustpack.store"),
    ("GitHub", "https://github.com/MSatyam-Mishra/crust"),
];

impl SiteState {
    fn nav(&self, palette: &Palette, width: f32, toggle: impl Fn(()) + Clone + 'static) -> Widget {
        let narrow = width < NARROW;

        let mut row: Vec<Widget> = vec![logo(palette), Spacer::new().into_widget()];
        // On a phone the links would wrap under the logo and push the bar to
        // two lines, so they fold away and the source link carries the rest.
        if !narrow {
            for (label, url) in NAV {
                let url = url.to_string();
                row.push(
                    MouseRegion::new(
                        GestureDetector::new(
                            Padding::new(
                                EdgeInsets::symmetric(0.0, 12.0),
                                Text::new(label.to_string())
                                    .style(palette.body().font_size(Type::SMALL).height(1.2)),
                            ),
                        )
                        .on_tap(move || {
                            crust::services::launch_url(&url);
                        }),
                    )
                    .cursor(MouseCursor::Click)
                    .into_widget(),
                );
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

fn logo(palette: &Palette) -> Widget {
    Row::new(children![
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
    .cross_axis_alignment(CrossAxisAlignment::Center)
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
