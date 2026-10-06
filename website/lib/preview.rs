//! A live component, and the code that made it.
//!
//! The docs are a Crust app, so a button in an example can be a *real button* —
//! not a screenshot of one, not a video, not an iframe running a different
//! stack. You hover it and it responds, because it is the same widget the
//! reader is about to write.
//!
//! That is worth the trouble: a screenshot goes stale the moment the component
//! changes, and nobody notices for months. This cannot go stale, because if it
//! stopped compiling the site would not build.

use crust::widgets::*;
use shadcn_ui as sh;

use super::code;
use super::theme::{Palette, Type};

/// One documented component: what it is called, what it does, the code, and
/// the thing itself.
pub struct Preview {
    pub title: &'static str,
    pub blurb: &'static str,
    pub source: &'static str,
    /// Built fresh each time, because a widget is consumed by the tree it
    /// goes into.
    pub build: fn(&Palette) -> Widget,
}

/// The two-pane box: the component on top, its source underneath.
///
/// Stacked rather than side by side, so the code is never squeezed into a
/// column too narrow to read — the one thing a reader is certain to want to
/// copy is the part that must not wrap.
pub fn show(preview: &Preview, palette: &Palette) -> Widget {
    let stage = Container::new()
        .padding(EdgeInsets::symmetric(28.0, 24.0))
        .decoration(
            BoxDecoration::new()
                .color(palette.surface)
                .border(Border::all(palette.border, 1.0))
                .border_radius(BorderRadius::circular(12.0)),
        )
        .child(Align::new(Alignment::CENTER_LEFT, stage_contents(preview, palette)).width_factor(1.0));

    Column::new(children![
        Text::new(preview.title.to_string()).style(
            palette.heading(Type::HEADING).height(1.3),
        ),
        SizedBox::new().height(6.0),
        Text::new(preview.blurb.to_string()).style(palette.muted_text().font_size(Type::SMALL)),
        SizedBox::new().height(14.0),
        stage,
        SizedBox::new().height(10.0),
        code::block(preview.source, palette),
        SizedBox::new().height(34.0),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .main_axis_size(MainAxisSize::Min)
    .into_widget()
}

/// The component itself, under its own design system's theme.
///
/// shadcn components read `Theme::of(context)`, so they need a `Shadcn` above
/// them. Giving each preview its own also means the stage looks like the thing
/// a reader will get in their app rather than like this page.
fn stage_contents(preview: &Preview, palette: &Palette) -> Widget {
    let built = (preview.build)(palette);
    if palette.dark {
        sh::Shadcn::dark(built).into_widget()
    } else {
        sh::Shadcn::light(built).into_widget()
    }
}

// ---------------------------------------------------------------------------
// The components themselves
// ---------------------------------------------------------------------------

fn row(children: Vec<Widget>) -> Widget {
    Wrap::new(children).spacing(10.0).run_spacing(10.0).into_widget()
}

/// Everything the components page documents, in the order it shows them.
pub fn components() -> Vec<Preview> {
    vec![
        Preview {
            title: "Button",
            blurb: "Six variants and three sizes. Every one of these is live — hover them.",
            source: r#"Button::new("Primary").on_pressed(|| ())
Button::new("Secondary").secondary().on_pressed(|| ())
Button::new("Outline").outline().on_pressed(|| ())
Button::new("Ghost").ghost().on_pressed(|| ())
Button::new("Destructive").destructive().on_pressed(|| ())"#,
            build: |_| {
                row(children![
                    sh::Button::new("Primary").on_pressed(|| ()),
                    sh::Button::new("Secondary").secondary().on_pressed(|| ()),
                    sh::Button::new("Outline").outline().on_pressed(|| ()),
                    sh::Button::new("Ghost").ghost().on_pressed(|| ()),
                    sh::Button::new("Destructive").destructive().on_pressed(|| ()),
                ])
            },
        },
        Preview {
            title: "Input",
            blurb: "A text field with a label and a hint. Click it and type.",
            source: r#"Input::new()
    .label("Email")
    .placeholder("you@example.com")
    .width(280.0)"#,
            build: |_| {
                sh::Input::new().label("Email").placeholder("you@example.com").width(280.0).into_widget()
            },
        },
        Preview {
            title: "Textarea",
            blurb: "The same, over several lines. Real multi-line editing — wrapping, \
                    selection, the caret following you up and down.",
            source: r#"Textarea::new()
    .label("Notes")
    .placeholder("Anything worth remembering")
    .rows(3)
    .width(320.0)"#,
            build: |_| {
                sh::Textarea::new()
                    .label("Notes")
                    .placeholder("Anything worth remembering")
                    .rows(3)
                    .width(320.0)
                    .into_widget()
            },
        },
        Preview {
            title: "Badge",
            blurb: "Small status labels.",
            source: r#"Badge::new("Default")
Badge::new("Secondary").secondary()
Badge::new("Outline").outline()
Badge::new("Destructive").destructive()"#,
            build: |_| {
                row(children![
                    sh::Badge::new("Default"),
                    sh::Badge::new("Secondary").secondary(),
                    sh::Badge::new("Outline").outline(),
                    sh::Badge::new("Destructive").destructive(),
                ])
            },
        },
        Preview {
            title: "Alert",
            blurb: "A titled message, for something the reader needs to know.",
            source: r#"Alert::new()
    .title("Heads up")
    .description("A published package commits its Cargo.toml.")"#,
            build: |_| {
                sh::Alert::new()
                    .title("Heads up")
                    .description("A published package commits its Cargo.toml.")
                    .into_widget()
            },
        },
        Preview {
            title: "Card",
            blurb: "A titled container for anything that belongs together.",
            source: r#"Card::new(children![
    CardHeader::new()
        .title("Deploy")
        .description("Push to main and it ships."),
    Button::new("Deploy now").on_pressed(|| ()),
])
.width(320.0)"#,
            build: |_| {
                sh::Card::new(children![
                    sh::CardHeader::new().title("Deploy").description("Push to main and it ships."),
                    sh::Button::new("Deploy now").on_pressed(|| ()),
                ])
                .width(320.0)
                .into_widget()
            },
        },
        Preview {
            title: "Toggle and Checkbox",
            blurb: "Both keep their own state, so they work here as they would anywhere.",
            source: r#"Switch::new(on).on_changed(|v| ())
Checkbox::new(checked).label("Accept").on_changed(|v| ())"#,
            build: |_| {
                row(children![
                    sh::Switch::new(true).label("Wi-Fi").on_changed(|_| ()),
                    SizedBox::new().width(20.0),
                    sh::Checkbox::new(true).label("Accept").on_changed(|_| ()),
                ])
            },
        },
        Preview {
            title: "Progress",
            blurb: "A determinate bar.",
            source: "Progress::new(0.62)",
            build: |_| SizedBox::new().width(280.0).child(sh::Progress::new(0.62)).into_widget(),
        },
        Preview {
            title: "Separator",
            blurb: "A rule between things.",
            source: r#"Separator::new()"#,
            build: |_| SizedBox::new().width(280.0).child(sh::Separator::new()).into_widget(),
        },
    ]
}
