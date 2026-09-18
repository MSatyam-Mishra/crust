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
