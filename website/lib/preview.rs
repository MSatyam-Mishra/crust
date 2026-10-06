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

use crust::material::{
    CircularProgressIndicator, Divider, InputDecoration, LinearProgressIndicator, ListTile, TextField,
};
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
    /// Which part of the sidebar it appears under.
    pub group: Group,
    /// Built fresh each time, because a widget is consumed by the tree it
    /// goes into.
    pub build: fn(&Palette) -> Widget,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// The framework's own widgets.
    Widgets,
    /// shadcn/ui, which ships with the SDK.
    Components,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Widgets => "Widgets",
            Group::Components => "Components",
        }
    }
}

/// Everything documented, widgets first.
pub fn all() -> Vec<Preview> {
    let mut all = widgets();
    all.extend(components());
    all
}

/// The component and its source, as two tabs over the same space.
///
/// shadcn's own documentation does this, and it is the better arrangement: the
/// thing and the code that made it are two views of one example rather than
/// two things stacked. The page already carries the title, so this is only
/// the example.
pub fn bare(preview: &Preview, palette: &Palette) -> Widget {
    stage(preview, palette, false)
}

fn stage(preview: &Preview, palette: &Palette, titled: bool) -> Widget {
    let shown = Container::new()
        .padding(EdgeInsets::symmetric(32.0, 24.0))
        .decoration(
            BoxDecoration::new()
                .color(palette.surface)
                .border(Border::all(palette.border, 1.0))
                .border_radius(BorderRadius::circular(10.0)),
        )
        .child(Align::new(Alignment::CENTER_LEFT, stage_contents(preview, palette)).width_factor(1.0));

    let tabs = sh::Tabs::new(0)
        .tab(sh::Tab::new("Preview").content(shown))
        .tab(sh::Tab::new("Code").content(code::block(preview.source, palette)));

    let mut column: Vec<Widget> = Vec::new();
    if titled {
        column.push(Text::new(preview.title.to_string()).style(palette.heading(Type::HEADING).height(1.3)).into_widget());
        column.push(SizedBox::new().height(6.0).into_widget());
        column.push(
            Text::new(preview.blurb.to_string()).style(palette.muted_text().font_size(Type::SMALL)).into_widget(),
        );
        column.push(SizedBox::new().height(14.0).into_widget());
    }
    // The tabs read `Theme::of`, like every other shadcn component.
    column.push(themed(tabs.into_widget(), palette));
    column.push(SizedBox::new().height(34.0).into_widget());

    Column::new(column).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget()
}

/// Puts a shadcn theme over `child` without the page background `Shadcn` adds.
fn themed(child: Widget, palette: &Palette) -> Widget {
    let theme = if palette.dark { sh::Theme::dark() } else { sh::Theme::light() };
    Provider::new(theme, DefaultTextStyle::new(theme.body(), child)).into_widget()
}

/// The component itself, under its own design system's theme.
///
/// shadcn components read `Theme::of(context)`, so a preview has to provide
/// one. What it must *not* do is use `Shadcn` itself: that paints the page
/// background behind whatever it wraps, which on a preview stage is a dark
/// rectangle the size of the component sitting on a lighter card. The theme
/// without the chrome is what a stage wants.
fn stage_contents(preview: &Preview, palette: &Palette) -> Widget {
    themed((preview.build)(palette), palette)
}

// ---------------------------------------------------------------------------
// The components themselves
// ---------------------------------------------------------------------------

fn row(children: Vec<Widget>) -> Widget {
    Wrap::new(children).spacing(10.0).run_spacing(10.0).into_widget()
}

/// The framework's own widgets — what you get before any design system.
///
/// Shown under `Shadcn` like the components are, only so the previews sit on
/// the same background; none of these come from it.
pub fn widgets() -> Vec<Preview> {
    vec![
        Preview {
            title: "Text",
            blurb: "A run of text in one style. Styling a word differently means a second Text.",
            group: Group::Widgets,
            source: r#"Text::new("The quick brown fox")
    .style(TextStyle::new().font_size(20.0).font_weight(FontWeight::W600))"#,
            build: |p| {
                Text::new("The quick brown fox")
                    .style(p.heading(20.0))
                    .into_widget()
            },
        },
        Preview {
            title: "Container",
            blurb: "A box: padding, a colour, a border, a corner radius. The one that turns a widget into a card.",
            group: Group::Widgets,
            source: r#"Container::new()
    .padding(EdgeInsets::all(16.0))
    .decoration(
        BoxDecoration::new()
            .color(theme.card)
            .border(Border::all(theme.border, 1.0))
            .border_radius(BorderRadius::circular(12.0)),
    )
    .child(Text::new("In a box"))"#,
            build: |p| {
                Container::new()
                    .padding(EdgeInsets::all(16.0))
                    .decoration(
                        BoxDecoration::new()
                            .color(p.card)
                            .border(Border::all(p.border, 1.0))
                            .border_radius(BorderRadius::circular(12.0)),
                    )
                    .child(Text::new("In a box").style(p.body()))
                    .into_widget()
            },
        },
        Preview {
            title: "TextField",
            blurb: "The framework's own text input, before any design system. Click it and type — selection, the caret and the clipboard all work.",
            group: Group::Widgets,
            source: r#"TextField::new()
    .decoration(InputDecoration::new().label_text("Name"))"#,
            build: |_| {
                SizedBox::new()
                    .width(280.0)
                    .child(TextField::new().decoration(InputDecoration::new().label_text("Name")))
                    .into_widget()
            },
        },
        Preview {
            title: "SelectableText",
            blurb: "Text a reader can drag across and copy. A canvas has nothing for the browser to select, so selection is the framework's job.",
            group: Group::Widgets,
            source: r#"SelectableText::new("Drag across me, then press Ctrl+C.")"#,
            build: |p| {
                SelectableText::new("Drag across me, then press Ctrl+C.")
                    .style(p.body())
                    .selection_color(p.accent.with_opacity(0.3))
                    .into_widget()
            },
        },
        Preview {
            title: "Column and Row",
            blurb: "Stack things down, or across. The two you will reach for most.",
            group: Group::Widgets,
            source: r#"Column::new(children![
    Text::new("First"),
    Text::new("Second"),
])
.cross_axis_alignment(CrossAxisAlignment::Start)"#,
            build: |p| {
                Row::new(children![
                    Column::new(children![
                        Text::new("First").style(p.body()),
                        Text::new("Second").style(p.body()),
                    ])
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .main_axis_size(MainAxisSize::Min),
                    SizedBox::new().width(40.0),
                    Row::new(children![
                        Text::new("Left").style(p.body()),
                        SizedBox::new().width(12.0),
                        Text::new("Right").style(p.body()),
                    ])
                    .main_axis_size(MainAxisSize::Min),
                ])
                .main_axis_size(MainAxisSize::Min)
                .into_widget()
            },
        },
        Preview {
            title: "Expanded",
            blurb: "Shares out whatever room is left. The flex numbers are a ratio.",
            group: Group::Widgets,
            source: r#"Row::new(children![
    Expanded::new(box_of("1")).flex(1),
    Expanded::new(box_of("2")).flex(2),
])"#,
            build: |p| {
                let cell = |label: &str, c: Color| {
                    Container::new()
                        .height(44.0)
                        .alignment(Alignment::CENTER)
                        .decoration(BoxDecoration::new().color(c).border_radius(BorderRadius::circular(8.0)))
                        .child(Text::new(label.to_string()).style(p.body().color(p.on_accent)))
                };
                SizedBox::new()
                    .width(360.0)
                    .child(Row::new(children![
                        Expanded::new(cell("flex 1", p.accent)).flex(1),
                        SizedBox::new().width(8.0),
                        Expanded::new(cell("flex 2", p.muted)).flex(2),
                    ]))
                    .into_widget()
            },
        },
        Preview {
            title: "Stack",
            blurb: "One thing over another, positioned against the edges.",
            group: Group::Widgets,
            source: r#"Stack::new(children![
    ColoredBox::new(color, SizedBox::expand()),
    Positioned::new(badge).top(8.0).right(8.0),
])"#,
            build: |p| {
                SizedBox::new()
                    .width(240.0)
                    .height(90.0)
                    .child(Stack::new(children![
                        Container::new()
                            .decoration(
                                BoxDecoration::new().color(p.code_background).border_radius(BorderRadius::circular(10.0)),
                            )
                            .child(SizedBox::expand()),
                        Positioned::new(sh::Badge::new("new")).top(8.0).right(8.0),
                    ]))
                    .into_widget()
            },
        },
        Preview {
            title: "Wrap",
            blurb: "Flows onto the next line instead of overflowing.",
            group: Group::Widgets,
            source: r#"Wrap::new(tags).spacing(8.0).run_spacing(8.0)"#,
            build: |_| {
                let tags: Vec<Widget> = ["layout", "text", "input", "scrolling", "animation", "testing", "web"]
                    .iter()
                    .map(|t| sh::Badge::new(*t).outline().into_widget())
                    .collect();
                SizedBox::new().width(300.0).child(Wrap::new(tags).spacing(8.0).run_spacing(8.0)).into_widget()
            },
        },
        Preview {
            title: "Icon",
            blurb: "Vectors on a 24x24 grid, not a font — so they scale and take the colour they are given. `IconData::svg` reads the path data a published icon set ships, so the logos below are the real outlines rather than drawings of them.",
            group: Group::Widgets,
            source: r#"Icon::new(Icons::SEARCH).size(28.0).color(theme.accent)"#,
            build: |p| {
                let mut shown: Vec<Widget> = crate::logos::ALL
                    .iter()
                    .map(|(_, data)| Icon::new(*data).size(26.0).color(p.accent).into_widget())
                    .collect();
                shown.extend(
                    crate::marks::ALL
                        .iter()
                        .map(|(_, data)| Icon::new(*data).size(26.0).color(p.muted).into_widget()),
                );
                Wrap::new(shown).spacing(14.0).run_spacing(12.0).into_widget()
            },
        },
        Preview {
            title: "ListTile",
            blurb: "A row with something at each end — the building block of a settings list.",
            group: Group::Widgets,
            source: r#"ListTile::new()
    .leading(Icon::new(Icons::SEARCH))
    .title(Text::new("Search"))
    .subtitle(Text::new("Find anything"))"#,
            build: |p| {
                SizedBox::new()
                    .width(330.0)
                    .child(ListTile::new()
                        .leading(Icon::new(crate::marks::PACKAGE).color(p.accent))
                        .title(Text::new("Packages").style(p.body()))
                        .subtitle(Text::new("One index, no server").style(p.muted_text().font_size(13.0))))
                    .into_widget()
            },
        },
        Preview {
            title: "Progress",
            blurb: "A bar and a spinner. Leave the value off and they run indeterminate.",
            group: Group::Widgets,
            source: r#"LinearProgressIndicator::new().value(0.4)
CircularProgressIndicator::new().value(0.7)"#,
            build: |_| {
                Row::new(children![
                    SizedBox::new().width(220.0).child(LinearProgressIndicator::new().value(0.4)),
                    SizedBox::new().width(24.0),
                    SizedBox::new().width(28.0).height(28.0).child(CircularProgressIndicator::new().value(0.7)),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .main_axis_size(MainAxisSize::Min)
                .into_widget()
            },
        },
        Preview {
            title: "Divider",
            blurb: "A rule across whatever contains it.",
            group: Group::Widgets,
            source: "Divider::new()",
            build: |_| SizedBox::new().width(300.0).child(Divider::new()).into_widget(),
        },
        Preview {
            title: "GestureDetector",
            blurb: "Taps, drags and long presses on anything. Wrap what you want to be pressable.",
            group: Group::Widgets,
            source: r#"GestureDetector::new(child)
    .on_tap(|| println!("pressed"))"#,
            build: |p| {
                let _ = p;
                sh::Button::new("Try pressing me").outline().on_pressed(|| ()).into_widget()
            },
        },
    ]
}

/// Everything the components page documents, in the order it shows them.
pub fn components() -> Vec<Preview> {
    vec![
        Preview {
            title: "Button",
            blurb: "Six variants and three sizes. Every one of these is live — hover them.",
            group: Group::Components,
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
            group: Group::Components,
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
            group: Group::Components,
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
            group: Group::Components,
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
            group: Group::Components,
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
            group: Group::Components,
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
            group: Group::Components,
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
            group: Group::Components,
            source: "Progress::new(0.62)",
            build: |_| SizedBox::new().width(280.0).child(sh::Progress::new(0.62)).into_widget(),
        },
        Preview {
            title: "Separator",
            blurb: "A rule between things.",
            group: Group::Components,
            source: r#"Separator::new()"#,
            build: |_| SizedBox::new().width(280.0).child(sh::Separator::new()).into_widget(),
        },
    ]
}
