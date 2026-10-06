//! The documentation: a sidebar, a page, and live components.
//!
//! Structured as data rather than as a function per page, so a new section is
//! a row in [`GUIDES`] and the sidebar, the routing and the content all
//! follow from it. There is no way to add a page and forget to link it.

use std::time::Duration;

use crust::widgets::*;

use super::code;
use super::preview;
use super::sections::{primary_button, rule, shell};
use super::theme::{Palette, Type, NARROW};

/// Which page of the docs is open. Also what the sidebar highlights.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Install,
    FirstApp,
    Model,
    Layout,
    Networking,
    Platforms,
    Packages,
    /// One documented widget or component, by its place in
    /// [`preview::all`]. Each gets its own page and its own sidebar entry,
    /// under the heading its group names.
    Item(usize),
}

/// The written pages. Everything else in the sidebar is a widget, and comes
/// from [`preview::all`] so a documented widget cannot be missing from it.
pub const GUIDES: &[(Section, &str, &str)] = &[
    (Section::Install, "Installation", "Getting started"),
    (Section::FirstApp, "Your first app", "Getting started"),
    (Section::Model, "Widgets and state", "Core"),
    (Section::Layout, "Layout", "Core"),
    (Section::Networking, "Networking", "Core"),
    (Section::Platforms, "Platforms", "Building"),
    (Section::Packages, "Packages", "Building"),
];

/// Every page in the order the sidebar lists them, which is also the order
/// the previous and next links walk.
pub fn order() -> Vec<(Section, String, String)> {
    let mut all: Vec<(Section, String, String)> =
        GUIDES.iter().map(|(s, l, g)| (*s, (*l).to_string(), (*g).to_string())).collect();
    for (i, item) in preview::all().iter().enumerate() {
        all.push((Section::Item(i), item.title.to_string(), item.group.label().to_string()));
    }
    all
}

// ---------------------------------------------------------------------------
// The shell: sidebar beside content
// ---------------------------------------------------------------------------

/// The whole docs page.
///
/// On a narrow screen the sidebar becomes a row of chips above the content:
/// a 220px column beside a 400px screen leaves nothing for the words.
pub fn page(
    current: Section,
    palette: &Palette,
    width: f32,
    go: impl Fn(Section) + Clone + 'static,
) -> Widget {
    let narrow = width < NARROW;
    let body = Column::new(children![
        content(current, palette, width),
        neighbours(current, palette, go.clone()),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .main_axis_size(MainAxisSize::Min)
    .into_widget();

    let inner: Widget = if narrow {
        Column::new(children![
            chips(current, palette, go),
            SizedBox::new().height(24.0),
            body,
        ])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
    } else {
        Row::new(children![
            SizedBox::new().width(216.0).child(sidebar(current, palette, go)),
            SizedBox::new().width(48.0),
            Expanded::new(body),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .into_widget()
    };

    Container::new()
        .color(palette.background)
        .padding(EdgeInsets::only().top(if narrow { 28.0 } else { 44.0 }).bottom(80.0))
        .child(shell(inner))
        .into_widget()
}

/// The previous and next page, at the foot of the one you are on.
fn neighbours(current: Section, palette: &Palette, go: impl Fn(Section) + Clone + 'static) -> Widget {
    let pages = order();
    let at = pages.iter().position(|(s, _, _)| *s == current).unwrap_or(0);
    let mut row: Vec<Widget> = Vec::new();
    if at > 0 {
        let (section, label, _) = &pages[at - 1];
        row.push(neighbour("Previous", label, *section, palette, go.clone()));
    }
    row.push(Spacer::new().into_widget());
    if at + 1 < pages.len() {
        let (section, label, _) = &pages[at + 1];
        row.push(neighbour("Next", label, *section, palette, go));
    }
    Padding::new(
        EdgeInsets::only().top(40.0),
        Column::new(children![rule(palette), SizedBox::new().height(18.0), Row::new(row)])
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min),
    )
    .into_widget()
}

fn neighbour(
    which: &str,
    label: &str,
    section: Section,
    palette: &Palette,
    go: impl Fn(Section) + 'static,
) -> Widget {
    MouseRegion::new(
        GestureDetector::new(
            Container::new()
                .padding(EdgeInsets::symmetric(10.0, 16.0))
                .decoration(
                    BoxDecoration::new()
                        .border(Border::all(palette.border, 1.0))
                        .border_radius(BorderRadius::circular(10.0)),
                )
                .child(
                    Column::new(children![
                        Text::new(which.to_string())
                            .style(palette.muted_text().font_size(Type::CAPTION)),
                        Text::new(label.to_string())
                            .style(palette.body().font_size(Type::SMALL).color(palette.accent).height(1.4)),
                    ])
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .main_axis_size(MainAxisSize::Min),
                ),
        )
        .on_tap(move || go(section)),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

/// The sidebar, grouped by the heading each section declares.
fn sidebar(current: Section, palette: &Palette, go: impl Fn(Section) + Clone + 'static) -> Widget {
    let mut column: Vec<Widget> = Vec::new();
    let mut group = String::new();
    for (section, label, heading) in order() {
        if heading != group {
            group = heading.clone();
            if !column.is_empty() {
                column.push(SizedBox::new().height(18.0).into_widget());
            }
            column.push(
                Padding::new(
                    EdgeInsets::only().bottom(8.0).left(12.0),
                    Text::new(heading.clone()).style(
                        palette
                            .muted_text()
                            .font_size(Type::CAPTION)
                            .font_weight(FontWeight::W600)
                            .height(1.2),
                    ),
                )
                .into_widget(),
            );
        }
        column.push(sidebar_link(section, &label, current == section, palette, go.clone()));
    }
    Column::new(column).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget()
}

/// One sidebar entry. The current one keeps a filled background, so where you
/// are is never a guess.
fn sidebar_link(
    section: Section,
    label: &str,
    active: bool,
    palette: &Palette,
    go: impl Fn(Section) + Clone + 'static,
) -> Widget {
    MouseRegion::new(
        GestureDetector::new(
            AnimatedContainer::new()
                .duration(Duration::from_millis(140))
                .curve(Curves::EASE_OUT)
                .padding(EdgeInsets::symmetric(8.0, 12.0))
                .decoration(
                    BoxDecoration::new()
                        .color(if active { palette.card } else { Color(0x0000_0000) })
                        .border_radius(BorderRadius::circular(8.0)),
                )
                .child(Text::new(label.to_string()).style(
                    palette
                        .body()
                        .font_size(Type::SMALL)
                        .color(if active { palette.accent } else { palette.muted })
                        .font_weight(if active { FontWeight::W600 } else { FontWeight::W400 })
                        .height(1.4),
                )),
        )
        .on_tap(move || go(section)),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

/// The narrow-screen sidebar: a wrapping row of chips.
fn chips(current: Section, palette: &Palette, go: impl Fn(Section) + Clone + 'static) -> Widget {
    let items: Vec<Widget> = order()
        .into_iter()
        .map(|(section, label, _)| {
            let active = section == current;
            let go = go.clone();
            MouseRegion::new(
                GestureDetector::new(
                    Container::new()
                        .margin(EdgeInsets::only().right(8.0))
                        .padding(EdgeInsets::symmetric(7.0, 13.0))
                        .decoration(
                            BoxDecoration::new()
                                .color(if active { palette.card } else { palette.surface })
                                .border(Border::all(
                                    if active { palette.accent } else { palette.border },
                                    1.0,
                                ))
                                .border_radius(BorderRadius::circular(999.0)),
                        )
                        .child(Text::new(label.clone()).style(
                            palette.body().font_size(Type::CAPTION).color(if active {
                                palette.accent
                            } else {
                                palette.muted
                            }),
                        )),
                )
                .on_tap(move || go(section)),
            )
            .cursor(MouseCursor::Click)
            .into_widget()
        })
        .collect();
    // One scrolling row, not a wrapping block. There are twenty-odd pages now,
    // and wrapped chips would be half a phone screen of navigation before any
    // of the page it is navigating.
    SingleChildScrollView::new(Row::new(items).main_axis_size(MainAxisSize::Min))
        .scroll_direction(Axis::Horizontal)
        .into_widget()
}

// ---------------------------------------------------------------------------
// Building blocks for a page
// ---------------------------------------------------------------------------

fn h1(text: &str, palette: &Palette) -> Widget {
    Padding::new(
        EdgeInsets::only().bottom(10.0),
        Text::new(text.to_string()).style(palette.heading(Type::SECTION)),
    )
    .into_widget()
}

fn h2(text: &str, palette: &Palette) -> Widget {
    Padding::new(
        EdgeInsets::only().top(18.0).bottom(8.0),
        Text::new(text.to_string()).style(palette.heading(Type::HEADING)),
    )
    .into_widget()
}

fn p(text: &str, palette: &Palette) -> Widget {
    Padding::new(
        EdgeInsets::only().bottom(12.0),
        Text::new(text.to_string()).style(palette.muted_text()),
    )
    .into_widget()
}

fn command(text: &str, palette: &Palette) -> Widget {
    Padding::new(EdgeInsets::only().bottom(14.0), code::command(text, palette)).into_widget()
}

fn sample(text: &str, palette: &Palette) -> Widget {
    Padding::new(EdgeInsets::only().bottom(16.0), code::block(text, palette)).into_widget()
}

/// A numbered step, for the installation guide.
fn step(number: usize, title: &str, body: Vec<Widget>, palette: &Palette) -> Widget {
    let mut column: Vec<Widget> = vec![
        Text::new(title.to_string())
            .style(palette.body().font_weight(FontWeight::W600).height(1.4))
            .into_widget(),
        SizedBox::new().height(8.0).into_widget(),
    ];
    column.extend(body);

    Padding::new(
        EdgeInsets::only().bottom(20.0),
        Row::new(children![
            Container::new()
                .width(26.0)
                .height(26.0)
                .alignment(Alignment::CENTER)
                .decoration(
                    BoxDecoration::new().color(palette.card).border_radius(BorderRadius::circular(13.0)),
                )
                .child(Text::new(number.to_string()).style(
                    palette.body().font_size(Type::CAPTION).color(palette.accent).height(1.0),
                )),
            SizedBox::new().width(14.0),
            Expanded::new(
                Column::new(column)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .main_axis_size(MainAxisSize::Min),
            ),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start),
    )
    .into_widget()
}

fn column(children: Vec<Widget>) -> Widget {
    Column::new(children).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget()
}

// ---------------------------------------------------------------------------
// The pages
// ---------------------------------------------------------------------------

fn content(section: Section, palette: &Palette, _width: f32) -> Widget {
    match section {
        Section::Install => install(palette),
        Section::FirstApp => first_app(palette),
        Section::Model => model(palette),
        Section::Layout => layout(palette),
        Section::Networking => networking(palette),
        Section::Item(i) => item(i, palette),
        Section::Platforms => platforms(palette),
        Section::Packages => packages(palette),
    }
}

fn install(palette: &Palette) -> Widget {
    column(vec![
        h1("Installation", palette),
        p(
            "There is no installer and nothing to sign up for. Crust is a folder: clone it, put its \
             bin directory on your PATH, and it brings its own Rust if the machine has none.",
            palette,
        ),
        SizedBox::new().height(10.0).into_widget(),
        step(
            1,
            "Clone the SDK",
            vec![command("git clone https://github.com/MSatyam-Mishra/crust.git", palette)],
            palette,
        ),
        step(
            2,
            "Put it on your PATH",
            vec![
                p("macOS and Linux — add this to your shell profile to keep it:", palette),
                command("export PATH=\"$PWD/crust/bin:$PATH\"", palette),
                p("Windows, in PowerShell:", palette),
                command("$env:Path = \"$PWD\\crust\\bin;$env:Path\"", palette),
            ],
            palette,
        ),
        step(
            3,
            "Check what you have",
            vec![
                p(
                    "doctor reports every platform it can build for and what is missing from the ones \
                     it cannot. Nothing outside the SDK folder is touched — the Rust toolchain it \
                     downloads lives in bin/cache.",
                    palette,
                ),
                command("crust doctor", palette),
            ],
            palette,
        ),
        h2("Or download a build", palette),
        p(
            "Every release carries an archive for Windows, macOS and Linux with the command already \
             compiled, so the first thing you run is instant.",
            palette,
        ),
        Row::new(children![primary_button("Download the latest release", palette, || {
            crust::services::launch_url("https://github.com/MSatyam-Mishra/crust/releases/latest");
        })])
        .main_axis_size(MainAxisSize::Min)
        .into_widget(),
    ])
}

fn first_app(palette: &Palette) -> Widget {
    column(vec![
        h1("Your first app", palette),
        p("Three commands from nothing to a window.", palette),
        command("crust create my_app\ncd my_app\ncrust run", palette),
        p(
            "crust run picks a device: your desktop by default, or name one with -d. The same project \
             builds for all six without changing a line.",
            palette,
        ),
        command("crust run -d chrome\ncrust run -d android\ncrust build web", palette),
        h2("What is in a project", palette),
        p(
            "lib/main.rs is the app. crust.yaml is the manifest — dependencies, fonts, assets, \
             per-platform settings. test/ holds widget tests, which run without a screen.",
            palette,
        ),
        command("crust test", palette),
    ])
}

fn model(palette: &Palette) -> Widget {
    column(vec![
        h1("Widgets and state", palette),
        p(
            "A widget is immutable configuration. Anything that changes lives in State, and set_state \
             is how you change it. If you have written Flutter, this is the same model with Rust's \
             punctuation.",
            palette,
        ),
        sample(
            r#"struct Counter;

impl StatefulWidget for Counter {
    type State = CounterState;
    fn create_state(&self) -> CounterState {
        CounterState { count: 0 }
    }
}

struct CounterState {
    count: i32,
}

impl State for CounterState {
    type Widget = Counter;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        Column::new(children![
            Text::new(self.count.to_string()),
            TextButton::new(Text::new("Add"))
                .on_pressed(context.set_state(|s| s.count += 1)),
        ])
        .into_widget()
    }
}"#,
            palette,
        ),
        h2("A widget with no state", palette),
        p("If nothing changes, implement StatelessWidget and return the tree.", palette),
        sample(
            r#"struct Greeting {
    name: String,
}

impl StatelessWidget for Greeting {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Text::new(format!("Hello, {}", self.name)).into_widget()
    }
}"#,
            palette,
        ),
    ])
}

fn layout(palette: &Palette) -> Widget {
    column(vec![
        h1("Layout", palette),
        p(
            "Column and Row stack things; Expanded shares what is left; Stack puts one thing over \
             another. Padding, Center and SizedBox do what they say.",
            palette,
        ),
        sample(
            r#"Row::new(children![
    // Takes exactly the room it needs.
    Icon::new(Icons::SEARCH),
    SizedBox::new().width(12.0),
    // Takes everything else.
    Expanded::new(Text::new("A title that might be long")),
    TextButton::new(Text::new("Edit")).on_pressed(|| ()),
])
.cross_axis_alignment(CrossAxisAlignment::Center)"#,
            palette,
        ),
        h2("When there are too many to fit", palette),
        p("Wrap flows onto the next line instead of overflowing.", palette),
        sample(
            r#"Wrap::new(tags)
    .spacing(8.0)
    .run_spacing(8.0)"#,
            palette,
        ),
        h2("Long lists", palette),
        p(
            "ListView builds only what is on screen, so a list of ten thousand costs the same as a \
             list of ten.",
            palette,
        ),
        sample(
            r#"ListView::builder(items.len(), move |_cx, i| {
    ListTile::new().title(Text::new(items[i].clone()))
})"#,
            palette,
        ),
    ])
}

fn networking(palette: &Palette) -> Widget {
    column(vec![
        h1("Networking", palette),
        p(
            "Http is the client. The same code runs on every platform — in a browser the request \
             becomes the page's fetch(), on a desktop it is a socket, and your code cannot tell.",
            palette,
        ),
        sample(
            r#"let packages = Task::new(async {
    Http::new()
        .get("https://crustpack.store/index.json")
        .await?
        .data_as::<Index>()
});"#,
            palette,
        ),
        h2("Showing the result", palette),
        p(
            "FutureBuilder rebuilds when the task finishes, so waiting, failing and succeeding are \
             three arms of one match.",
            palette,
        ),
        sample(
            r#"FutureBuilder::new(packages, |_cx, snapshot| {
    if snapshot.connection_state == ConnectionState::Waiting {
        return Text::new("Loading...").into_widget();
    }
    match &snapshot.data {
        Some(Ok(index)) => list(index),
        Some(Err(why)) => Text::new(why.clone()).into_widget(),
        None => SizedBox::new().into_widget(),
    }
})"#,
            palette,
        ),
        h2("Configuring it once", palette),
        sample(
            r#"let http = Http::with_options(
    BaseOptions::new()
        .base_url("https://api.example.com")
        .connect_timeout(Duration::from_secs(5)),
);"#,
            palette,
        ),
    ])
}

/// One widget's page: what it is, how to get it, and the example.
fn item(index: usize, palette: &Palette) -> Widget {
    let all = preview::all();
    let Some(entry) = all.get(index) else {
        return column(vec![h1("Not documented", palette)]);
    };

    let mut children = vec![
        // The group it belongs to, so a page opened from a link still says
        // whether this is the framework or the design system.
        Text::new(entry.group.label().to_string())
            .style(palette.muted_text().font_size(Type::CAPTION).color(palette.accent))
            .into_widget(),
        SizedBox::new().height(6.0).into_widget(),
        h1(entry.title, palette),
        p(entry.blurb, palette),
    ];

    if entry.group == preview::Group::Components {
        children.push(h2("Installation", palette));
        children.push(p("shadcn/ui ships with the SDK, so this is one line:", palette));
        children.push(command("crust pkg add shadcn_ui", palette));
        children.push(p("Then wrap your app once and every component finds its theme:", palette));
        children.push(sample("Shadcn::dark(MyApp)", palette));
    }

    children.push(h2("Example", palette));
    children.push(preview::bare(entry, palette));
    column(children)
}

fn platforms(palette: &Palette) -> Widget {
    column(vec![
        h1("Platforms", palette),
        p(
            "One codebase, six targets. Crust draws every pixel itself, so a button is the same \
             button everywhere — and when it is not, that is a bug rather than a platform.",
            palette,
        ),
        command(
            "crust run # this desktop\ncrust run -d chrome # a browser\ncrust run -d android # a device or emulator\ncrust build web # build/web/, ready to deploy",
            palette,
        ),
        h2("Shipping other files with a web build", palette),
        p(
            "Anything in your project's web/ folder is copied into build/web/ beside the \
             WebAssembly — a hosting config, a robots.txt, a serverless function. So a build is \
             deployable as it stands.",
            palette,
        ),
        h2("What is not there yet", palette),
        p(
            "iOS has no HTTP, pickers or clipboard. The browser has no file pickers, clipboard or \
             URL access. These are written down rather than glossed over.",
            palette,
        ),
    ])
}

fn packages(palette: &Palette) -> Widget {
    column(vec![
        h1("Packages", palette),
        p(
            "crustpack.store is the index. It holds no code — a package lives in its author's own \
             repository, and the index records where.",
            palette,
        ),
        command("crust pkg search charts\ncrust pkg add shadcn_ui\ncrust pkg get", palette),
        h2("From a git repository", palette),
        p("Either Flutter form works in crust.yaml:", palette),
        sample(
            r#"dependencies:
  my_package:
    git:
      url: https://github.com/someone/my_package.git
      ref: v1.0.0
  other:
    git: https://github.com/someone/other.git"#,
            palette,
        ),
        h2("Publishing one", palette),
        p(
            "publish checks everything the index checks, writes the portable Cargo.toml your package \
             has to commit, and opens the pull request that lists it.",
            palette,
        ),
        command("crust pkg login\ncrust pkg publish --submit", palette),
        SizedBox::new().height(8.0).into_widget(),
        Row::new(children![primary_button("Browse crustpack.store", palette, || {
            crust::services::launch_url("https://crustpack.store");
        })])
        .main_axis_size(MainAxisSize::Min)
        .into_widget(),
    ])
}


#[cfg(test)]
mod tests {
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    fn docs(section: Section, width: f32) -> WidgetTester {
        crate::theme::load_fonts();
        let palette = Palette::dark();
        let built = page(section, &palette, width, |_| ());
        let mut tester = WidgetTester::with_size(
            ColoredBox::new(palette.background, SingleChildScrollView::new(built)),
            Size::new(width, 2200.0),
        );
        tester.pump();
        tester
    }

    #[test]
    fn every_section_in_the_sidebar_renders_a_page() {
        // A sidebar entry that leads nowhere is worse than one that is absent,
        // and the two come from the same list — so this walks it.
        for (section, label, _) in order() {
            let tester = docs(section, 1280.0);
            assert!(
                tester.has_text(&label),
                "{label} is in the sidebar but its page is empty: {:?}",
                tester.texts()
            );
        }
    }

    #[test]
    fn the_install_page_gives_commands_that_work() {
        // These are what a reader pastes first. If they are wrong, nothing
        // after them matters.
        let said = docs(Section::Install, 1280.0).texts().join(" ");
        assert!(said.contains("git clone https://github.com/MSatyam-Mishra/crust.git"), "{said}");
        assert!(said.contains("crust doctor"), "{said}");
        assert!(said.contains("Download the latest release"), "{said}");
    }

    #[test]
    fn a_component_page_renders_the_live_component() {
        // The point of the page: it is a real widget, so its own text reaches
        // the screen through the real build.
        let at = |title: &str| {
            preview::all().iter().position(|p| p.title == title).unwrap_or_else(|| panic!("no {title} page"))
        };
        let tester = docs(Section::Item(at("Button")), 1280.0);
        for text in ["Primary", "Destructive"] {
            assert!(tester.has_text(text), "{text} is missing: {:?}", tester.texts());
        }
        // And it is behind a tab, with the code behind the other one.
        assert!(tester.has_text("Preview"), "the preview tab is missing: {:?}", tester.texts());
        assert!(tester.has_text("Code"), "the code tab is missing: {:?}", tester.texts());
    }

    #[test]
    fn every_documented_widget_has_its_own_sidebar_entry() {
        // The sidebar and the pages come from one list, so a widget cannot be
        // documented and unreachable.
        let pages = order();
        for item in preview::all() {
            assert!(
                pages.iter().any(|(_, label, _)| label == item.title),
                "{} has a page but no way to reach it",
                item.title
            );
        }
        assert!(pages.iter().any(|(_, _, g)| g == "Widgets"), "no Widgets heading");
        assert!(pages.iter().any(|(_, _, g)| g == "Components"), "no Components heading");
    }

    #[test]
    fn the_networking_page_does_not_mention_the_old_name() {
        // The client is `Http`. The old name was Dart's, and a doc page is
        // exactly where a rename gets missed.
        // Code is drawn one widget per token, so joining the screen's text puts
        // spaces inside `Http::new()`. The tokens themselves are what to check.
        let texts = docs(Section::Networking, 1280.0).texts();
        assert!(texts.iter().any(|t| t == "Http"), "the client is not named: {texts:?}");
        assert!(
            !texts.iter().any(|t| t.contains("Dio")),
            "the old name is still on the page: {texts:?}"
        );
    }

    #[test]
    fn a_phone_gets_chips_instead_of_a_sidebar() {
        // A 216px sidebar beside a 420px screen leaves nothing for the words,
        // so the navigation folds above the content instead.
        let narrow = docs(Section::Install, 420.0);
        // Not the page title: "Installation" is also a chip, and `find_text`
        // would match that one. "Clone the SDK" appears only in the body.
        let heading = narrow.find_text("Clone the SDK").expect("the first step");
        // A real chip, not a group heading: "Components" is a heading now.
        let chip = narrow.find_text("Installation").expect("a navigation chip");
        assert!(
            chip.top < heading.top,
            "the navigation should sit above the content on a phone: chip at {}, heading at {}",
            chip.top,
            heading.top
        );
    }
}
