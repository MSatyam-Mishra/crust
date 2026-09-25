//! The site, tested the way any Crust app is: build it, pump it, read what
//! reached the screen.
//!
//! The index and the READMEs come from the network in the real thing, so the
//! tests hand the page builders the data directly — what is worth checking is
//! that a package turns into the right page and that a README turns into the
//! right widgets, not that `fetch` works.

#[path = "../lib/main.rs"]
#[allow(dead_code, unused_attributes)]
mod app;

use app::index::{Index, Package, Release};
use app::markdown::{self, Block, Span};
use crust::geometry::Size;
use crust::testing::WidgetTester;
use shadcn_ui::*;

fn package(name: &str, sdk: bool) -> Package {
    Package {
        name: name.to_string(),
        description: format!("Everything {name} does, in one sentence."),
        repository: "https://github.com/someone/thing".into(),
        license: Some("MIT".into()),
        homepage: None,
        tags: vec!["charts".into(), "dataviz".into()],
        sdk,
        latest: "0.2.1".into(),
        versions: vec![
            Release { version: "0.2.1".into(), tag: Some("v0.2.1".into()) },
            Release { version: "0.2.0".into(), tag: Some("v0.2.0".into()) },
        ],
        readme_url: "https://raw.githubusercontent.com/someone/thing/v0.2.1/README.md".into(),
    }
}

/// The publish page is long, and a tap lands where the widget was painted —
/// so it needs a surface tall enough to hold the whole thing.
fn tall_page(child: Widget) -> WidgetTester {
    app::markdown::load_fonts();
    let mut tester = WidgetTester::with_size(
        Shadcn::light(SingleChildScrollView::new(Padding::new(EdgeInsets::all(20.0), child))),
        Size::new(860.0, 2400.0),
    );
    tester.pump();
    tester
}

fn page(child: Widget) -> WidgetTester {
    // The fonts a web build embeds; `#[crust::main]` loads them for real.
    app::markdown::load_fonts();
    let mut tester = WidgetTester::with_size(
        Shadcn::light(SingleChildScrollView::new(Padding::new(EdgeInsets::all(20.0), child))),
        Size::new(860.0, 900.0),
    );
    tester.pump();
    tester
}

// ---------------------------------------------------------------------------
// The list
// ---------------------------------------------------------------------------

#[test]
fn the_list_shows_every_package_and_how_to_add_one() {
    let index = Index { packages: vec![package("crust_charts", false), package("shadcn_ui", true)] };
    let tester = page(app::package_list(
        &index,
        &TextEditingController::new(),
        &Theme::light(),
        |_| (),
        |_| (),
    ));
    assert!(tester.has_text("Packages for Crust"), "{:?}", tester.texts());
    assert!(tester.has_text("crust_charts"));
    assert!(tester.has_text("shadcn_ui"));
    assert!(tester.has_text("crust pkg add <name>"), "the command is on the page");
    assert!(tester.has_text("2 packages, each living in its author's own repository. Add one by name:"));
}

#[test]
fn a_package_that_ships_with_the_sdk_says_so() {
    let index = Index { packages: vec![package("shadcn_ui", true)] };
    let tester = page(app::package_list(&index, &TextEditingController::new(), &Theme::light(), |_| (), |_| ()));
    assert!(tester.has_text("ships with the SDK"), "{:?}", tester.texts());
}

#[test]
fn the_search_box_narrows_the_list() {
    let index = Index { packages: vec![package("crust_charts", false), package("crust_maps", false)] };
    let query = TextEditingController::with_text("maps");
    let tester = page(app::package_list(&index, &query, &Theme::light(), |_| (), |_| ()));
    assert!(tester.has_text("crust_maps"));
    assert!(!tester.has_text("crust_charts"), "the other one is filtered out: {:?}", tester.texts());
}

#[test]
fn searching_for_something_that_is_not_there_says_so() {
    let index = Index { packages: vec![package("crust_charts", false)] };
    let query = TextEditingController::with_text("zzz");
    let tester = page(app::package_list(&index, &query, &Theme::light(), |_| (), |_| ()));
    assert!(tester.has_text("Nothing matches"), "{:?}", tester.texts());
}

#[test]
fn an_empty_index_invites_the_first_package() {
    let tester = page(app::package_list(
        &Index { packages: Vec::new() },
        &TextEditingController::new(),
        &Theme::light(),
        |_| (),
        |_| (),
    ));
    assert!(tester.has_text("No packages yet"), "{:?}", tester.texts());
}

#[test]
fn clicking_a_card_opens_that_package() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let opened: Rc<RefCell<Option<String>>> = Default::default();
    let sink = opened.clone();
    let index = Index { packages: vec![package("crust_charts", false)] };
    let mut tester = page(app::package_list(
        &index,
        &TextEditingController::new(),
        &Theme::light(),
        move |(name, _url)| *sink.borrow_mut() = Some(name),
        |_| (),
    ));
    tester.tap_text("crust_charts");
    assert_eq!(opened.borrow().as_deref(), Some("crust_charts"));
}

// ---------------------------------------------------------------------------
// One package
// ---------------------------------------------------------------------------

#[test]
fn a_package_page_shows_what_to_put_in_crust_yaml() {
    let tester = page(app::package_page(&package("crust_charts", false), None, &Theme::light(), |_| ()));
    assert!(tester.has_text("crust pkg add crust_charts"), "{:?}", tester.texts());
    assert!(tester.has_text("    git: https://github.com/someone/thing.git"));
    assert!(tester.has_text("    tag: v0.2.1"));
    assert!(tester.has_text("0.2.1, 0.2.0"), "every version is listed");
}

#[test]
fn an_sdk_package_is_added_by_name_rather_than_cloned() {
    let tester = page(app::package_page(&package("shadcn_ui", true), None, &Theme::light(), |_| ()));
    assert!(tester.has_text("    sdk: crust"), "{:?}", tester.texts());
}

#[test]
fn the_back_link_goes_back() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let went: Rc<RefCell<bool>> = Default::default();
    let sink = went.clone();
    let mut tester = page(app::package_page(
        &package("crust_charts", false),
        None,
        &Theme::light(),
        move |_| *sink.borrow_mut() = true,
    ));
    tester.tap_text("← all packages");
    assert!(*went.borrow());
}

// ---------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------

#[test]
fn inline_runs_are_picked_apart() {
    let spans = markdown::spans("plain **bold** and *thin* and `code`");
    assert_eq!(spans[0], Span { text: "plain ".into(), bold: false, italic: false, code: false, link: None });
    assert!(spans.iter().any(|s| s.bold && s.text == "bold"));
    assert!(spans.iter().any(|s| s.italic && s.text == "thin"));
    assert!(spans.iter().any(|s| s.code && s.text == "code"));
}

#[test]
fn a_link_keeps_its_label_and_loses_its_url() {
    let spans = markdown::spans("see [the docs](https://example.com) for more");
    let link = spans.iter().find(|s| s.is_link()).expect("a link span");
    assert_eq!(link.text, "the docs", "the label is what is shown");
    assert_eq!(link.link.as_deref(), Some("https://example.com"), "and the URL is what it opens");
    assert!(!spans.iter().any(|s| s.text.contains("https://example.com")), "the URL is not read out: {spans:?}");
}

#[test]
fn an_image_becomes_its_alt_text() {
    let spans = markdown::spans("![the gallery](doc/gallery.png)");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].text, "[the gallery]");
}

#[test]
fn a_stray_asterisk_is_left_alone() {
    let spans = markdown::spans("2 * 3 = 6");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].text, "2 * 3 = 6");
}

#[test]
fn blocks_come_out_in_the_order_they_were_written() {
    let source = "# Title\n\nA paragraph.\n\n- one\n- two\n\n```rust\nlet a = 1;\n```\n\n> quoted\n\n---\n";
    let blocks = markdown::blocks(source);
    assert_eq!(blocks[0], Block::Heading(1, "Title".into()));
    assert_eq!(blocks[1], Block::Paragraph("A paragraph.".into()));
    assert_eq!(blocks[2], Block::Bullets(vec!["one".into(), "two".into()]));
    assert_eq!(blocks[3], Block::Code("let a = 1;".into()));
    assert_eq!(blocks[4], Block::Quote(vec!["quoted".into()]));
    assert_eq!(blocks[5], Block::Rule);
}

#[test]
fn fenced_code_keeps_every_character_it_was_given() {
    let blocks = markdown::blocks("```\nlet a = 1 < 2 && 3 > 2;\n  indented\n```");
    assert_eq!(blocks[0], Block::Code("let a = 1 < 2 && 3 > 2;\n  indented".into()));
}

#[test]
fn a_numbered_list_is_not_a_bulleted_one() {
    assert_eq!(markdown::blocks("1. one\n2. two")[0], Block::Numbers(vec!["one".into(), "two".into()]));
}

#[test]
fn a_table_becomes_a_header_and_rows() {
    let blocks = markdown::blocks("| A | B |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |");
    assert_eq!(
        blocks[0],
        Block::Table(
            vec!["A".into(), "B".into()],
            vec![vec!["1".into(), "2".into()], vec!["3".into(), "4".into()]]
        )
    );
}

#[test]
fn a_paragraph_joins_the_lines_it_was_wrapped_over() {
    assert_eq!(markdown::blocks("one\ntwo\nthree")[0], Block::Paragraph("one two three".into()));
}

#[test]
fn a_whole_readme_renders_to_widgets_that_reach_the_screen() {
    // The package's own README, so this breaks if the renderer does.
    let source = include_str!("../../../packages/ui/shadcn/README.md");
    let widgets = markdown::render(source, &Theme::light());
    assert!(widgets.len() > 40, "a long README makes a lot of widgets, got {}", widgets.len());

    let tester = page(
        Column::new(widgets)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min)
            .into_widget(),
    );
    assert!(tester.has_text("shadcn_ui"), "the title: {:?}", &tester.texts()[..8.min(tester.texts().len())]);
    // A paragraph is one Text per word, so a sentence shows up word by word.
    assert!(tester.has_text("shadcn/ui,"), "a word from the first paragraph");
}

#[test]
fn a_bold_word_in_a_paragraph_is_still_a_word_on_the_page() {
    let widgets = markdown::render("some **emphatic** words here", &Theme::light());
    let tester = page(Column::new(widgets).main_axis_size(MainAxisSize::Min).into_widget());
    for word in ["some", "emphatic", "words", "here"] {
        assert!(tester.has_text(word), "{word} is missing: {:?}", tester.texts());
    }
}

#[test]
fn a_long_paragraph_runs_onto_more_than_one_line() {
    // What `Wrap` is for: the words flow, rather than running off the edge.
    let words = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau";
    let widgets = markdown::render(words, &Theme::light());
    // Narrow on purpose: wide enough and there would be nothing to wrap.
    let mut tester = WidgetTester::with_size(
        Shadcn::light(Padding::new(
            EdgeInsets::all(20.0),
            Column::new(widgets).main_axis_size(MainAxisSize::Min),
        )),
        Size::new(320.0, 600.0),
    );
    tester.pump();
    let first = tester.find_text("alpha").expect("the first word");
    let last = tester.find_text("tau").expect("the last word");
    assert!(last.top > first.top, "the paragraph wrapped");
}

// ---------------------------------------------------------------------------
// Publishing
// ---------------------------------------------------------------------------

#[test]
fn the_publish_page_says_what_the_four_steps_are() {
    let tester = page(app::publish::page(&Theme::light(), |_| ()));
    for text in [
        "Publish a package",
        "Fill in crust.yaml",
        "Run crust pkg publish",
        "Tag the release",
        "Open a pull request",
        "Start the pull request",
    ] {
        assert!(tester.has_text(text), "{text} is missing: {:?}", tester.texts());
    }
    // The command, spelled out rather than described.
    assert!(tester.has_text("crust pkg publish"), "{:?}", tester.texts());
    assert!(tester.has_text("git tag v0.2.1"));
}

#[test]
fn it_says_there_is_nothing_to_upload() {
    // The question this page exists to answer: there is no upload button, and
    // that is the design rather than something missing.
    let tester = page(app::publish::page(&Theme::light(), |_| ()));
    assert!(
        tester.texts().iter().any(|t| t.contains("upload")),
        "it should say so outright: {:?}",
        tester.texts()
    );
}

#[test]
fn the_pull_request_button_opens_githubs_new_file_form() {
    crust::services::clear_launched();
    let mut tester = tall_page(app::publish::page(&Theme::light(), |_| ()));
    tester.tap_text("Start the pull request");
    let opened = crust::services::launched_urls();
    assert_eq!(opened.len(), 1, "one link, not none: {opened:?}");
    let url = &opened[0];
    assert!(url.starts_with("https://github.com/"), "{url}");
    assert!(url.contains("/new/master?filename=crustpack.store/packages/"), "it opens the right path: {url}");
    assert!(url.contains("value=name%3A%20crust_charts"), "with the entry filled in: {url}");
}

#[test]
fn the_guide_button_opens_the_guide() {
    crust::services::clear_launched();
    let mut tester = tall_page(app::publish::page(&Theme::light(), |_| ()));
    tester.tap_text("Read the full guide");
    assert_eq!(crust::services::launched_urls(), vec![app::publish::PUBLISHING_GUIDE]);
}

#[test]
fn a_link_in_a_readme_opens_when_it_is_clicked() {
    crust::services::clear_launched();
    let widgets = markdown::render("see [the docs](https://example.com/page) for more", &Theme::light());
    let mut tester = page(Column::new(widgets).main_axis_size(MainAxisSize::Min).into_widget());
    tester.tap_text("docs");
    assert_eq!(crust::services::launched_urls(), vec!["https://example.com/page"]);
}

#[test]
fn a_link_a_readme_should_not_have_does_nothing() {
    crust::services::clear_launched();
    let widgets = markdown::render("[click](javascript:alert(1))", &Theme::light());
    let mut tester = page(Column::new(widgets).main_axis_size(MainAxisSize::Min).into_widget());
    // It is not even made into a link, so there is nothing to click; and if
    // it were, `launch_url` would refuse the scheme.
    if tester.has_text("click") {
        tester.tap_text("click");
    }
    assert!(crust::services::launched_urls().is_empty(), "{:?}", crust::services::launched_urls());
}

// ---------------------------------------------------------------------------
// The pictures in the README
// ---------------------------------------------------------------------------

/// Writes the screenshots `crustpack.store/README.md` shows. Kept as a test so
/// they cannot drift from what the site actually renders.
#[test]
fn screenshots() {
    fn sample(name: &str, description: &str, sdk: bool, tags: &[&str]) -> Package {
        Package {
            name: name.into(),
            description: description.into(),
            repository: "https://github.com/someone/crust_charts".into(),
            license: Some("MIT OR Apache-2.0".into()),
            homepage: Some("https://crust-charts.example".into()),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            sdk,
            latest: "0.2.1".into(),
            versions: vec![Release { version: "0.2.1".into(), tag: Some("v0.2.1".into()) }],
            readme_url: "https://example.invalid/README.md".into(),
        }
    }

    let index = Index {
        packages: vec![
            sample("shadcn_ui", "shadcn/ui for Crust: the same tokens, sizes and components, drawn by Crust's engine.", true, &["ui", "design-system", "shadcn"]),
            sample("crust_charts", "Charts for Crust: line, bar, pie and scatter, drawn by the engine.", false, &["charts", "dataviz"]),
            sample("crust_maps", "Slippy maps with vector tiles, panning and pinch zoom.", false, &["maps", "tiles"]),
        ],
    };

    for (file, dark) in [("site-light", false), ("site-dark", true)] {
        markdown::load_fonts();
        let theme = if dark { Theme::dark() } else { Theme::light() }.with_font("Inter");
        let mut tester = WidgetTester::with_size(
            Shadcn::new(theme, SingleChildScrollView::new(Center::new(
                SizedBox::new().width(820.0).child(Padding::new(
                    EdgeInsets::symmetric(28.0, 20.0),
                    app::package_list(&index, &TextEditingController::new(), &theme, |_| (), |_| ()),
                )),
            ))),
            Size::new(900.0, 640.0),
        );
        tester.pump();
        tester.pump_for(std::time::Duration::from_millis(30));
        tester.screenshot(format!("../doc/{file}.png")).expect("the screenshot is written");
    }
}
