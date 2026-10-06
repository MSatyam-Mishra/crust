//! The pieces of the home page, in the order they appear.
//!
//! The shape follows swift.org: a hero, three cards for the things people
//! actually build, then alternating feature sections each carrying the code
//! that backs the claim, then the platforms, then how to start.
//!
//! Every code sample here is real — the counter is
//! [`skills/crust/examples/counter.rs`](../../../skills/crust/examples/counter.rs),
//! which CI compiles on every push. A homepage sample that does not build is
//! the fastest way to lose someone in their first five minutes.

use crust::widgets::*;

use super::code;
use super::marks;
use super::motion::{self, Hoverable};
use super::theme::{Palette, Type, GUTTER, NARROW, PAGE_WIDTH};

/// Centres a section's content in a column no wider than [`PAGE_WIDTH`].
///
/// Everything on the page goes through this, including the nav bar, so the
/// logo and the first word of every section share a left edge.
pub fn shell<M: 'static>(child: impl IntoWidget<M>) -> Widget {
    Center::new(ConstrainedBox::new(
        BoxConstraints::new(0.0, PAGE_WIDTH + GUTTER * 2.0, 0.0, f32::INFINITY),
        Padding::new(EdgeInsets::symmetric(0.0, GUTTER), child),
    ))
    .into_widget()
}

/// A band of full-width colour with its content shelled inside.
fn band<M: 'static>(background: Color, vertical: f32, child: impl IntoWidget<M>) -> Widget {
    Container::new()
        .color(background)
        .padding(EdgeInsets::symmetric(vertical, 0.0))
        .child(shell(child))
        .into_widget()
}

fn heading(text: &str, size: f32, palette: &Palette) -> Widget {
    Text::new(text.to_string()).style(palette.heading(size)).into_widget()
}

fn body(text: &str, palette: &Palette) -> Widget {
    Text::new(text.to_string()).style(palette.muted_text()).into_widget()
}

fn gap(height: f32) -> Widget {
    SizedBox::new().height(height).into_widget()
}

// ---------------------------------------------------------------------------
// The hero
// ---------------------------------------------------------------------------

/// The first screen: what this is, in one sentence, and the command that
/// starts it.
pub fn hero(palette: &Palette, width: f32, on_install: impl Fn() + 'static) -> Widget {
    let narrow = width < NARROW;
    let size = if narrow { Type::HERO_SMALL } else { Type::HERO };

    let mut column: Vec<Widget> = vec![
        // Swift leads with one sentence that says what the thing is, then
        // three words for what it is like. The same two beats.
        Text::new("Crust is a fast, portable UI framework for Rust.")
            .style(palette.heading(size))
            .into_widget(),
        gap(20.0),
        Text::new("One codebase. Six platforms. Its own renderer.")
            .style(palette.muted_text().font_size(if narrow { Type::BODY } else { Type::SUBHEAD }))
            .into_widget(),
        gap(32.0),
        code::command("crust create my_app\ncd my_app && crust run", palette),
        gap(24.0),
    ];

    let buttons = vec![
        primary_button("Get started", palette, on_install),
        SizedBox::new().width(12.0).into_widget(),
        secondary_button("Browse packages", palette, || {
            crust::services::launch_url("https://crustpack.store");
        }),
    ];
    column.push(
        Wrap::new(buttons).spacing(0.0).run_spacing(12.0).into_widget(),
    );

    let content = Container::new()
        .padding(EdgeInsets::only()
            .top(if narrow { 56.0 } else { 88.0 })
            .bottom(if narrow { 48.0 } else { 64.0 }))
        .child(shell(
            Column::new(column).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min),
        ));

    // swift.org washes the top of its hero and fades into the page. Crust has
    // no gradients, so the wash is painted as bands behind the content —
    // enough of them that the steps are below what an eye resolves.
    Stack::new(children![
        Positioned::fill(wash(palette.hero_top, palette.hero_bottom)),
        // The first screen arrives; everything below it is already in place.
        motion::enter(18.0, content),
    ])
    .into_widget()
}

/// How many strips the wash is painted in. Enough that the step between two
/// of them is below a unit per channel for the colours used here.
const WASH_STRIPS: usize = 64;

/// A vertical fade from `top` to `bottom`.
///
/// Crust has no gradients, so this paints one: horizontal strips, each a
/// little further along the fade. It is a [`CustomPaint`] rather than a column
/// of boxes because a column divides the height into fractions, and a strip
/// that starts at y = 10.4 is drawn with a soft edge — sixty-four soft edges
/// is visible banding. Painting directly means each strip can be rounded to
/// whole pixels and overlap the next by one, so there are no seams at all.
pub fn wash(top: Color, bottom: Color) -> Widget {
    CustomPaint::new(move |canvas, rect| {
        for i in 0..WASH_STRIPS {
            let t = i as f32 / (WASH_STRIPS - 1) as f32;
            let y = rect.top + rect.height * (i as f32 / WASH_STRIPS as f32);
            let next = rect.top + rect.height * ((i + 1) as f32 / WASH_STRIPS as f32);
            let y = y.floor();
            // One pixel of overlap, so rounding can never leave a gap showing
            // whatever is behind the wash.
            let height = (next.ceil() - y) + 1.0;
            canvas.draw_rect(Rect::from_ltwh(rect.left, y, rect.width, height), mix(top, bottom, t));
        }
    })
    .into_widget()
}

/// `a` at `t = 0`, `b` at `t = 1`, straight down each channel.
///
/// Mixing in sRGB rather than a linear space makes a fade between two similar
/// colours very slightly dark in the middle. Between two *dissimilar* ones it
/// would be visible; both washes here are a tint of their own background, so
/// it is not — and doing it properly would mean a colour-space conversion for
/// a difference nobody can see.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let from = ((a.0 >> shift) & 0xFF) as f32;
        let to = ((b.0 >> shift) & 0xFF) as f32;
        ((from + (to - from) * t).round() as u32) << shift
    };
    Color(0xFF000000 | channel(16) | channel(8) | channel(0))
}

pub fn primary_button(label: &str, palette: &Palette, on_pressed: impl Fn() + 'static) -> Widget {
    MouseRegion::new(
        GestureDetector::new(
            Container::new()
                .padding(EdgeInsets::symmetric(13.0, 24.0))
                .decoration(
                    BoxDecoration::new().color(palette.accent).border_radius(BorderRadius::circular(10.0)),
                )
                .child(Text::new(label.to_string()).style(
                    palette.body().color(palette.on_accent).font_weight(FontWeight::W600).height(1.2),
                )),
        )
        .on_tap(on_pressed),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

pub fn secondary_button(label: &str, palette: &Palette, on_pressed: impl Fn() + 'static) -> Widget {
    MouseRegion::new(
        GestureDetector::new(
            Container::new()
                .padding(EdgeInsets::symmetric(13.0, 24.0))
                .decoration(
                    BoxDecoration::new()
                        .color(palette.card)
                        .border(Border::all(palette.border, 1.0))
                        .border_radius(BorderRadius::circular(10.0)),
                )
                .child(Text::new(label.to_string()).style(
                    palette.body().font_weight(FontWeight::W600).height(1.2),
                )),
        )
        .on_tap(on_pressed),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

// ---------------------------------------------------------------------------
// What people build with it
// ---------------------------------------------------------------------------

struct Pillar {
    title: &'static str,
    body: &'static str,
    detail: &'static str,
    mark: IconData,
}

const PILLARS: &[Pillar] = &[
    Pillar {
        title: "Desktop apps",
        mark: marks::DESKTOP,
        body: "Windows, macOS and Linux from one build, drawing every pixel itself rather than \
               asking the system for a widget set that differs on each.",
        detail: "crust run -d windows",
    },
    Pillar {
        title: "Mobile apps",
        mark: marks::PHONE,
        body: "Android and iOS from the same code, presenting straight to the native surface — \
               no webview between your app and the screen.",
        detail: "crust run -d android",
    },
    Pillar {
        title: "The browser",
        mark: marks::WEB,
        body: "WebAssembly drawing into a canvas. The same engine as everywhere else, so the page \
               is the app rather than a port of it.",
        detail: "crust build web",
    },
];

/// The three-card row under the hero.
pub fn pillars(palette: &Palette, width: f32) -> Widget {
    let columns = if width < NARROW { 1 } else { 3 };
    let available = width.min(PAGE_WIDTH + GUTTER * 2.0) - GUTTER * 2.0;
    let card_width = (available - 20.0 * (columns - 1) as f32) / columns as f32;

    let cards: Vec<Widget> = PILLARS
        .iter()
        .enumerate()
        .map(|(i, pillar)| {
            let card = SizedBox::new()
                .width(card_width)
                .child(
                    Hoverable::new(
                        palette,
                        Padding::new(
                            EdgeInsets::all(24.0),
                            Column::new(children![
                                Icon::new(pillar.mark).size(28.0).color(palette.accent),
                                gap(14.0),
                                heading(pillar.title, Type::HEADING, palette),
                                gap(10.0),
                                body(pillar.body, palette),
                                gap(16.0),
                                Text::new(pillar.detail.to_string())
                                    .style(palette.mono(Type::CAPTION).color(palette.accent)),
                            ])
                            .cross_axis_alignment(CrossAxisAlignment::Start)
                            .main_axis_size(MainAxisSize::Min),
                        ),
                    ),
                );
            let _ = i;
            card.into_widget()
        })
        .collect();

    band(
        palette.background,
        if width < NARROW { 48.0 } else { 72.0 },
        Wrap::new(cards).spacing(20.0).run_spacing(20.0),
    )
}

// ---------------------------------------------------------------------------
// The feature sections
// ---------------------------------------------------------------------------

/// One claim, with the code that backs it.
fn feature(
    title: &str,
    lead: &str,
    sample: &str,
    palette: &Palette,
    width: f32,
    background: Color,
) -> Widget {
    let narrow = width < NARROW;
    let text = Column::new(children![
        heading(title, Type::SECTION, palette),
        gap(14.0),
        body(lead, palette),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_size(MainAxisSize::Min);

    let content: Widget = if narrow {
        Column::new(children![text, gap(28.0), code::block(sample, palette)])
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min)
            .into_widget()
    } else {
        Row::new(children![
            Expanded::new(text).flex(5),
            SizedBox::new().width(40.0),
            Expanded::new(code::block(sample, palette)).flex(6),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .into_widget()
    };

    band(background, if narrow { 48.0 } else { 80.0 }, content)
}

const COUNTER: &str = r#"#[crust::main]
fn main() {
    run_app(Counter);
}

impl State for CounterState {
    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        Column::new(children![
            Text::new(self.count.to_string()),
            TextButton::new(Text::new("Add"))
                .on_pressed(context.set_state(|s| s.count += 1)),
        ])
        .into_widget()
    }
}"#;

const ASYNC: &str = r#"// An HTTP request is the same code on a phone,
// a desktop and in a browser — there it becomes fetch().
let packages = Task::new(async {
    Http::new().get("https://crustpack.store/index.json")
        .await?
        .data_as::<Index>()
});

FutureBuilder::new(packages, |_cx, snapshot| {
    match &snapshot.data {
        Some(Ok(index)) => list(index),
        Some(Err(why)) => Text::new(why.clone()).into_widget(),
        None => Spinner::new().into_widget(),
    }
})"#;

const SYNTAX: &str = r#"// Three syntaxes, mixable in one app.
flutter! {
    Column(children: [
        Text("Hello"),
        ElevatedButton(onPressed: greet, child: Text("Hi")),
    ])
}

swift! {
    VStack {
        Text("Hello").font(.title)
        Button("Hi", action: greet)
    }
}"#;

/// The feature sections, alternating background so they read as separate.
pub fn features(palette: &Palette, width: f32) -> Vec<Widget> {
    vec![
        feature(
            "Familiar",
            "If you have written Flutter, you already know this: widgets, state, set_state, a build \
             method that returns a tree. 117 of them ship in the box, and shadcn/ui comes with the \
             SDK for when you want a design system rather than a box of parts.",
            COUNTER,
            palette,
            width,
            palette.surface,
        ),
        feature(
            "The same code everywhere",
            "There is one engine and one set of widgets, so a platform is a build target rather \
             than a rewrite. HTTP, animation, navigation and tests behave the same on all six — a \
             request becomes the page's fetch() in a browser and a socket on a desktop, and your \
             code does not know which.",
            ASYNC,
            palette,
            width,
            palette.background,
        ),
        feature(
            "Write it how you like",
            "Rust builders, Flutter's syntax, or SwiftUI's — all three compile to the same widget \
             tree, and all three can appear in one file. Porting a screen from an app you already \
             have is mostly a matter of changing the punctuation.",
            SYNTAX,
            palette,
            width,
            palette.surface,
        ),
    ]
}

// ---------------------------------------------------------------------------
// Platforms
// ---------------------------------------------------------------------------

const PLATFORMS: &[(&str, &str, IconData)] = &[
    ("Windows", "x86-64 and ARM", marks::DESKTOP),
    ("macOS", "Apple silicon and Intel", marks::APPLE),
    ("Linux", "X11 and Wayland", marks::LINUX),
    ("Android", "API 21 and up", marks::ANDROID),
    ("iOS", "13 and up", marks::PHONE),
    ("Web", "WebAssembly", marks::WEB),
];

pub fn platforms(palette: &Palette, width: f32) -> Widget {
    let columns = if width < NARROW { 2 } else { 3 };
    let available = width.min(PAGE_WIDTH + GUTTER * 2.0) - GUTTER * 2.0;
    let card_width = (available - 16.0 * (columns - 1) as f32) / columns as f32;

    let cards: Vec<Widget> = PLATFORMS
        .iter()
        .enumerate()
        .map(|(i, (name, detail, mark))| {
            let card = SizedBox::new().width(card_width).child(Hoverable::new(
                palette,
                Padding::new(
                    EdgeInsets::symmetric(18.0, 20.0),
                    Row::new(children![
                        Icon::new(*mark).size(24.0).color(palette.accent),
                        SizedBox::new().width(14.0),
                        Expanded::new(
                            Column::new(children![
                                Text::new(name.to_string())
                                    .style(palette.body().font_weight(FontWeight::W600).height(1.3)),
                                Text::new(detail.to_string())
                                    .style(palette.muted_text().font_size(Type::SMALL)),
                            ])
                            .cross_axis_alignment(CrossAxisAlignment::Start)
                            .main_axis_size(MainAxisSize::Min),
                        ),
                    ])
                    .cross_axis_alignment(CrossAxisAlignment::Center),
                ),
            ));
            let _ = i;
            card.into_widget()
        })
        .collect();

    band(
        palette.background,
        if width < NARROW { 48.0 } else { 80.0 },
        Column::new(children![
            heading("Six platforms, one build command", Type::SECTION, palette),
            gap(14.0),
            body(
                "No webview, no DOM, no native control set to reconcile. Crust draws its own \
                 pixels, so a button is the same button everywhere — and when it is not, that is \
                 a bug rather than a platform.",
                palette,
            ),
            gap(32.0),
            Wrap::new(cards).spacing(16.0).run_spacing(16.0),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .main_axis_size(MainAxisSize::Min),
    )
}

// ---------------------------------------------------------------------------
// The numbers
// ---------------------------------------------------------------------------

/// Four figures, each one measured rather than claimed.
///
/// Every number here can be checked from the repository, which is the only
/// reason to print numbers at all. A marketing page that rounds them up is a
/// page nobody believes the rest of.
const NUMBERS: &[(&str, &str, &str)] = &[
    ("6", "platforms", "from one codebase"),
    ("117", "widgets", "in the box"),
    ("0.9 MB", "on the web", "this page, compressed"),
    ("20 ms", "to start", "once it has downloaded"),
];

pub fn numbers(palette: &Palette, width: f32) -> Widget {
    let columns = if width < NARROW { 2 } else { 4 };
    let available = width.min(PAGE_WIDTH + GUTTER * 2.0) - GUTTER * 2.0;
    let cell = (available - 20.0 * (columns - 1) as f32) / columns as f32;

    let cells: Vec<Widget> = NUMBERS
        .iter()
        .enumerate()
        .map(|(i, (figure, label, detail))| {
            let cell = SizedBox::new().width(cell).child(
                Column::new(children![
                    Text::new(figure.to_string()).style(
                        palette.heading(Type::SECTION).color(palette.accent).height(1.1),
                    ),
                    gap(6.0),
                    Text::new(label.to_string())
                        .style(palette.body().font_weight(FontWeight::W600).height(1.3)),
                    Text::new(detail.to_string()).style(palette.muted_text().font_size(Type::SMALL)),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
            );
            let _ = i;
            cell.into_widget()
        })
        .collect();

    band(
        palette.surface,
        if width < NARROW { 44.0 } else { 64.0 },
        Wrap::new(cells).spacing(20.0).run_spacing(28.0),
    )
}

// ---------------------------------------------------------------------------
// What it does not do
// ---------------------------------------------------------------------------

const HONEST: &[(&str, &str)] = &[
    (
        "It draws everything itself",
        "There is no webview, no DOM and no native control set underneath. That is why a button looks the same on six platforms — and why anything the engine has not drawn yet simply is not there.",
    ),
    (
        "It is young",
        "Hot reload is missing. So is rich text, and a popover that hangs off the thing that opened it. iOS has no HTTP or pickers yet. These are written down rather than glossed over, because finding them yourself at midnight is worse.",
    ),
    (
        "It is one person's work",
        "There is one package on crustpack.store so far. If you need an ecosystem today, this is not that. If you want to read the whole framework in an afternoon, it is 48,000 lines and you can.",
    ),
];

/// The section that says what is missing.
///
/// Every framework's site has a page of reasons to adopt it and none of
/// reasons not to, which is why nobody believes any of them. This is here
/// because somebody deciding in five minutes deserves the real shape of the
/// thing, and because the gaps are not secret — they are in the repository's
/// own handoff notes.
pub fn honest(palette: &Palette, width: f32) -> Widget {
    let narrow = width < NARROW;
    let rows: Vec<Widget> = HONEST
        .iter()
        .enumerate()
        .map(|(i, (title, text))| {
            let row = Padding::new(
                EdgeInsets::only().bottom(22.0),
                Column::new(children![
                    Text::new(title.to_string())
                        .style(palette.body().font_weight(FontWeight::W600).height(1.4)),
                    gap(4.0),
                    body(text, palette),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
            );
            let _ = i;
            row.into_widget()
        })
        .collect();

    let mut column = vec![
        heading("What it is not", Type::SECTION, palette),
        gap(14.0),
        body(
            "The parts a page like this usually leaves out. None of it is a secret — it is all in the repository's own notes — and you should know it before you spend an afternoon.",
            palette,
        ),
        gap(30.0),
    ];
    column.extend(rows);

    band(
        palette.background,
        if narrow { 48.0 } else { 80.0 },
        Column::new(column).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min),
    )
}

// ---------------------------------------------------------------------------
// Getting started
// ---------------------------------------------------------------------------

pub fn get_started(palette: &Palette, width: f32) -> Widget {
    let narrow = width < NARROW;
    let steps = Column::new(children![
        heading("Start in about a minute", Type::SECTION, palette),
        gap(14.0),
        body(
            "The SDK brings its own Rust if the machine has none, so there is nothing to install \
             first. Clone it, put bin/ on your PATH, and crust doctor will tell you what is \
             missing for the platforms you care about.",
            palette,
        ),
        gap(28.0),
        code::command(
            "git clone https://github.com/MSatyam-Mishra/crust.git\nexport PATH=\"$PWD/crust/bin:$PATH\"\ncrust doctor\ncrust create my_app && cd my_app && crust run",
            palette,
        ),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_size(MainAxisSize::Min);

    band(palette.surface, if narrow { 48.0 } else { 80.0 }, steps)
}

// ---------------------------------------------------------------------------
// Footer
// ---------------------------------------------------------------------------

const FOOTER_LINKS: &[(&str, &str)] = &[
    ("Source", "https://github.com/MSatyam-Mishra/crust"),
    ("Packages", "https://crustpack.store"),
    ("Issues", "https://github.com/MSatyam-Mishra/crust/issues"),
];

/// A one-pixel rule. `Border` is uniform on all four sides, so a single edge
/// is a thin box rather than a border.
pub fn rule(palette: &Palette) -> Widget {
    ColoredBox::new(palette.border, SizedBox::new().height(1.0)).into_widget()
}

pub fn footer(palette: &Palette) -> Widget {
    let links: Vec<Widget> = FOOTER_LINKS
        .iter()
        .map(|(label, url)| {
            let url = url.to_string();
            MouseRegion::new(
                GestureDetector::new(
                    Text::new(label.to_string()).style(palette.muted_text().font_size(Type::SMALL)),
                )
                .on_tap(move || {
                    crust::services::launch_url(&url);
                }),
            )
            .cursor(MouseCursor::Click)
            .into_widget()
        })
        .collect();

    let inner = Container::new()
        .color(palette.background)
        .padding(EdgeInsets::only().top(32.0).bottom(32.0))
        .child(shell(
            Column::new(children![
                Wrap::new(links).spacing(24.0).run_spacing(8.0),
                gap(12.0),
                Text::new("Crust is open source, and this page is a Crust app compiled to WebAssembly.")
                    .style(palette.muted_text().font_size(Type::CAPTION)),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min),
        ));

    Column::new(children![rule(palette), inner])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::theme::load_fonts;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    /// One section on its own, at a given width, with the entrance turned off.
    ///
    /// `build` takes the section rather than the section itself, because a
    /// `motion::enter` decides whether to animate *while the tree is being
    /// built* — and an argument is evaluated before the function it is passed
    /// to. Handing over a closure is what puts the switch before the build
    /// instead of after it.
    fn section(build: impl FnOnce() -> Widget, width: f32) -> WidgetTester {
        load_fonts();
        let child = build();
        let mut tester = WidgetTester::with_size(
            ColoredBox::new(Palette::dark().background, SingleChildScrollView::new(child)),
            Size::new(width, 1400.0),
        );
        tester.pump();
        tester
    }

    #[test]
    fn every_platform_the_framework_claims_is_listed() {
        let palette = Palette::dark();
        let tester = section(|| platforms(&palette, 1280.0), 1280.0);
        for platform in ["Windows", "macOS", "Linux", "Android", "iOS", "Web"] {
            assert!(tester.has_text(platform), "{platform} is missing: {:?}", tester.texts());
        }
    }

    #[test]
    fn the_install_steps_are_the_ones_that_work() {
        // These are what someone will paste. They have to match what the SDK
        // actually asks for, which is a clone and a PATH — there is no
        // installer to point at.
        let palette = Palette::dark();
        let tester = section(|| get_started(&palette, 1280.0), 1280.0);
        let said = tester.texts().join(" ");
        assert!(said.contains("git clone https://github.com/MSatyam-Mishra/crust.git"), "{said}");
        assert!(said.contains("crust doctor"), "{said}");
    }

    #[test]
    fn a_narrow_window_folds_to_one_column() {
        // A phone gets the cards stacked, not three squeezed side by side.
        let palette = Palette::dark();
        let wide = section(|| pillars(&palette, 1280.0), 1280.0);
        let narrow = section(|| pillars(&palette, 420.0), 420.0);

        let first = wide
            .find_text("Desktop apps")
            .unwrap_or_else(|| panic!("the first card is missing; on screen: {:?}", wide.texts()));
        let second = wide.find_text("Mobile apps").expect("the second card");
        assert!(second.left > first.left + 100.0, "side by side on a desktop");

        let first = narrow.find_text("Desktop apps").expect("the first card");
        let second = narrow.find_text("Mobile apps").expect("the second card");
        assert!((second.left - first.left).abs() < 2.0, "stacked on a phone");
        assert!(second.top > first.top, "and in order");
    }

    #[test]
    fn the_wash_starts_and_ends_where_it_says() {
        let top = Color(0xFF000000);
        let bottom = Color(0xFFFFFFFF);
        assert_eq!(mix(top, bottom, 0.0), top);
        assert_eq!(mix(top, bottom, 1.0), bottom);
        // And the middle is the middle, not one end.
        let middle = mix(top, bottom, 0.5);
        assert!((((middle.0 >> 16) & 0xFF) as i32 - 128).abs() <= 1, "{middle:?}");
    }
}
