//! Custom fonts and rich text styles, in all three syntaxes.

use crust::material::*;
use crust::testing::WidgetTester;

static PACIFICO: &[u8] = include_bytes!("fonts/Pacifico-Regular.ttf");

fn load_pacifico() {
    FontLoader::new("Pacifico").add_font(PACIFICO).load();
}

fn snapshot(tester: &WidgetTester, name: &str) {
    if let Ok(dir) = std::env::var("CRUST_SCREENSHOTS") {
        tester.screenshot(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}

#[test]
fn custom_font_changes_metrics() {
    load_pacifico();
    let plain = TextStyle::new().font_size(24.0);
    let fancy = plain.font_family("Pacifico");
    let a = crust::text::measure_text("Hello Crust", &plain);
    let b = crust::text::measure_text("Hello Crust", &fancy);
    assert!((a - b).abs() > 2.0, "custom font should measure differently ({a} vs {b})");
    assert!(crust::text::has_font_family("Pacifico"));
    // Unknown families fall back to the system font.
    let unknown = plain.font_family("NoSuchFont");
    assert_eq!(crust::text::measure_text("Hello Crust", &unknown), a);
}

// --- Flutter syntax -----------------------------------------------------------

struct FlutterStyles;

impl StatelessWidget for FlutterStyles {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            MaterialApp(
                theme: ThemeData(useMaterial3: true),
                home: Scaffold(
                    body: Padding(
                        padding: EdgeInsets.all(16),
                        child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            spacing: 10,
                            children: [
                                Text("Pacifico heading", style: TextStyle(fontFamily: "Pacifico", fontSize: 32, color: Colors.deepPurple)),
                                Text("Bold weight", style: TextStyle(fontSize: 20, fontWeight: FontWeight.w700)),
                                Text("Italic style", style: TextStyle(fontSize: 20, fontStyle: FontStyle.italic)),
                                Text("Underlined", style: TextStyle(fontSize: 20, decoration: TextDecoration.underline, decorationColor: Colors.red)),
                                Text("Struck through", style: TextStyle(fontSize: 20, decoration: TextDecoration.lineThrough)),
                                Text("Wide letter spacing", style: TextStyle(fontSize: 20, letterSpacing: 4)),
                                Text("Wide word spacing here", style: TextStyle(fontSize: 20, wordSpacing: 16)),
                                Text("Highlighted", style: TextStyle(fontSize: 20, backgroundColor: Colors.yellow)),
                                SizedBox(
                                    width: 180,
                                    child: Text(
                                        "This sentence is far too long to fit on one line",
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: TextStyle(fontSize: 18),
                                    ),
                                ),
                            ],
                        ),
                    ),
                ),
            )
        }
    }
}

#[test]
fn flutter_text_styles() {
    load_pacifico();
    let tester = WidgetTester::new(FlutterStyles);
    for t in ["Pacifico heading", "Bold weight", "Italic style", "Underlined", "Struck through", "Highlighted"] {
        assert!(tester.has_text(t), "missing {t}; texts: {:?}", tester.texts());
    }
    let ellipsized = tester.texts().into_iter().find(|t| t.starts_with("This sentence")).unwrap();
    assert!(ellipsized.ends_with('…'), "got {ellipsized:?}");
    snapshot(&tester, "text_styles_flutter");
}

// --- Theme-wide font family ---------------------------------------------------

struct ThemedApp;

impl StatelessWidget for ThemedApp {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            MaterialApp(
                theme: ThemeData(fontFamily: "Pacifico"),
                home: Scaffold(body: Center(child: Text("Whole app in Pacifico"))),
            )
        }
    }
}

#[test]
fn theme_font_family_applies_everywhere() {
    load_pacifico();
    let tester = WidgetTester::new(ThemedApp);
    let r = tester.find_text("Whole app in Pacifico").unwrap();
    let system = crust::text::measure_text("Whole app in Pacifico", &TextStyle::new().font_size(14.0));
    assert!((r.width - system).abs() > 2.0, "theme family should change the measured width");
}

// --- SwiftUI syntax -------------------------------------------------------------

struct SwiftStyles;

impl StatelessWidget for SwiftStyles {
    fn build(&self, context: &mut BuildContext) -> Widget {
        swift! {
            VStack(alignment: .leading, spacing: 10) {
                Text("Custom font").font(.custom("Pacifico", size: 30))
                Text("Italic").italic()
                Text("Underline").underline()
                Text("Strikethrough").strikethrough()
                Text("Kerning").kerning(4)
                Text("Bold italic").bold().italic()
            }
            .padding()
        }
    }
}

#[test]
fn swift_text_styles() {
    load_pacifico();
    let tester = WidgetTester::new(crust::swiftui::WindowGroup::new(SwiftStyles));
    for t in ["Custom font", "Italic", "Underline", "Strikethrough", "Kerning", "Bold italic"] {
        assert!(tester.has_text(t), "missing {t}; texts: {:?}", tester.texts());
    }
    snapshot(&tester, "text_styles_swift");
}

// --- Safe area (status bar / gesture bar) ------------------------------------------

struct SafeAreaApp;

impl StatelessWidget for SafeAreaApp {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            MaterialApp(
                home: Scaffold(
                    appBar: AppBar(title: Text("Title")),
                    body: Column(children: [Text("Top of body")]),
                    floatingActionButton: FloatingActionButton(child: Icon(Icons.add)),
                ),
            )
        }
    }
}

#[test]
fn scaffold_respects_safe_area() {
    let mut tester = WidgetTester::new(SafeAreaApp);
    let title = tester.find_text("Title").unwrap();
    let body = tester.find_text("Top of body").unwrap();
    tester.set_safe_area(EdgeInsets::from_ltrb(0.0, 24.0, 0.0, 20.0));
    let title2 = tester.find_text("Title").unwrap();
    let body2 = tester.find_text("Top of body").unwrap();
    assert!((title2.top - title.top - 24.0).abs() < 1.0, "app bar content moves below the status bar");
    assert!((body2.top - body.top - 24.0).abs() < 1.0, "body starts below the taller app bar");
}

/// Laying out a paragraph is the most expensive part of a frame, so the result
/// is kept. What is kept has to be right: the same text at a different width,
/// in a different style, or with a new font, is a different layout.
#[test]
fn repeated_layouts_are_reused_but_never_confused() {
    use crust::text::TextLayout;

    let style = TextStyle::new().font_size(16.0);
    let text = "The quick brown fox jumps over the lazy dog, twice, without pausing for breath.";

    let wide = TextLayout::new(text, &style, 400.0, None);
    let narrow = TextLayout::new(text, &style, 120.0, None);
    assert!(narrow.lines.len() > wide.lines.len(), "a narrower box wraps more");

    // The same request again gives the same answer.
    let again = TextLayout::new(text, &style, 400.0, None);
    assert_eq!(again.lines.len(), wide.lines.len());
    assert_eq!(again.size, wide.size);

    // A bigger font is not the same layout.
    let bigger = TextLayout::new(text, &style.font_size(32.0), 400.0, None);
    assert!(bigger.size.width > wide.size.width || bigger.lines.len() > wide.lines.len());

    // Colour changes how text looks, not where it goes: it must not split the
    // cache, but it must still come back on the layout.
    let coloured = TextLayout::new(text, &style.color(Colors::RED), 400.0, None);
    assert_eq!(coloured.size, wide.size);
    assert_eq!(coloured.style.color, Some(Colors::RED));

    // Registering a font throws the cache away: the same text may be measured
    // differently once the font it asks for exists.
    assert!(crust::text::layout_cache_len() > 0);
    load_pacifico();
    assert_eq!(crust::text::layout_cache_len(), 0, "a new font must invalidate what was measured");
    let fancy = TextLayout::new(text, &style.font_family("Pacifico"), 400.0, None);
    assert!(fancy.size.height > 0.0);

    // Line limits and overflow are part of the answer too.
    let clipped = TextLayout::new(text, &style, 120.0, Some(2));
    assert_eq!(clipped.lines.len(), 2);
    assert!(clipped.lines[1].text.ends_with('…'), "{:?}", clipped.lines[1].text);
    assert!(TextLayout::new(text, &style, 120.0, None).lines.len() > 2, "the limit must not leak");
}

/// A `Text` that is only a space is a space wide, not nothing.
///
/// Trailing whitespace used to be trimmed from every line, including one that
/// was never wrapped. That is right for a line the wrapper *broke* — the space
/// the break consumed should not be drawn — and wrong for everything else.
///
/// It showed up building a syntax-highlighted code block out of one widget per
/// token: the gaps between tokens are tokens too, so `fn main()` was drawn as
/// `fnmain()`.
#[test]
fn a_text_of_only_spaces_takes_up_room() {
    // Against the font this repository carries, not whatever the machine
    // happens to have. A CI runner may have no fonts at all, and every width
    // then measures zero — which passes nothing and proves nothing.
    load_pacifico();
    let style = TextStyle::new().font_size(16.0).font_family("Pacifico");
    let none = crust::text::measure_text("", &style);
    let one = crust::text::measure_text(" ", &style);
    let three = crust::text::measure_text("   ", &style);

    assert!(one > none, "a space is wider than nothing: {one} vs {none}");
    assert!(three > one, "three spaces are wider than one: {three} vs {one}");
}

#[test]
fn trailing_spaces_survive_a_line_that_did_not_wrap() {
    load_pacifico();
    let style = TextStyle::new().font_size(16.0).font_family("Pacifico");
    let bare = crust::text::measure_text("fn", &style);
    let trailing = crust::text::measure_text("fn ", &style);
    assert!(trailing > bare, "`fn ` is wider than `fn`: {trailing} vs {bare}");
}

/// The other half: where a line really was broken, the space that was broken
/// at is still dropped, or the text would sit away from the edge it broke at.
#[test]
fn a_line_broken_at_a_space_does_not_keep_it() {
    load_pacifico();
    let style = TextStyle::new().font_size(16.0).font_family("Pacifico");
    // Narrow enough that this has to break at the space. Measured rather than
    // assumed, because how wide "aaaa bbbb" is depends on the font.
    let full = crust::text::measure_text("aaaa bbbb", &style);
    assert!(full > 0.0, "the font did not load, so nothing below means anything");
    let layout = crust::text::TextLayout::new("aaaa bbbb", &style, full * 0.6, None);
    assert!(layout.lines.len() >= 2, "it should have wrapped: {:?}", layout.lines.len());
    assert!(
        !layout.lines[0].text.ends_with(' '),
        "the broken line kept the space it broke at: {:?}",
        layout.lines[0].text
    );
    // And the last line, which was not broken, is untouched.
    assert_eq!(layout.lines[1].text, "bbbb");
}
