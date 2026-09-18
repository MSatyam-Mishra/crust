//! `copyWith` on styles and configuration types, in Flutter syntax and plain Rust.

use crust::material::*;
use crust::testing::WidgetTester;

#[test]
fn rust_copy_with_chains_overrides() {
    let base = TextStyle::new().font_size(14.0).color(Colors::BLACK);
    let big = base.copy_with().font_size(28.0).font_weight(FontWeight::BOLD);
    assert_eq!(big.font_size, Some(28.0));
    assert_eq!(big.color, Some(Colors::BLACK), "untouched fields are kept");
    assert_eq!(base.font_size, Some(14.0), "the original is unchanged");

    let insets = EdgeInsets::all(16.0).copy_with().top(0.0);
    assert_eq!(insets, EdgeInsets::from_ltrb(16.0, 0.0, 16.0, 16.0));

    let scheme = ColorScheme::from_seed(Colors::TEAL).copy_with().primary(Colors::RED);
    assert_eq!(scheme.primary, Colors::RED);
    assert_eq!(scheme.surface, ColorScheme::from_seed(Colors::TEAL).surface);

    let deco = BoxDecoration::new().color(Colors::BLUE).copy_with().border_radius(BorderRadius::circular(8.0));
    assert_eq!(deco.color, Some(Colors::BLUE));
    assert_eq!(deco.border_radius, Some(BorderRadius::circular(8.0)));

    let c = BoxConstraints::tight(Size::new(10.0, 10.0)).copy_with().max_width(50.0);
    assert_eq!((c.min_width, c.max_width), (10.0, 50.0));

    let side = BorderSide::new(Colors::BLACK, 1.0).copy_with().width(3.0);
    assert_eq!(side.width, 3.0);

    let icons = IconThemeData::default().copy_with().size(32.0);
    assert_eq!(icons.size, Some(32.0));

    let button = ButtonStyle::new().background_color(Colors::RED).merge(&ButtonStyle::new().elevation(4.0));
    assert_eq!((button.background_color, button.elevation), (Some(Colors::RED), Some(4.0)));
}

#[test]
fn theme_copy_with_keeps_fonts_when_recoloring() {
    let theme = ThemeData::new().font_family("Serif").copy_with().color_scheme(ColorScheme::from_seed_dark(Colors::TEAL));
    assert_eq!(theme.brightness, Brightness::Dark);
    assert_eq!(theme.text_theme.body_medium.font_family.map(|f| f.name()), Some("Serif"));
    assert_eq!(theme.text_theme.body_medium.color, Some(theme.color_scheme.on_surface));

    let tt = theme.text_theme.apply().body_color(Colors::RED).display_color(Colors::BLUE).font_size_factor(2.0);
    assert_eq!(tt.body_medium.color, Some(Colors::RED));
    assert_eq!(tt.headline_small.color, Some(Colors::BLUE));
    assert_eq!(tt.body_medium.font_size, Some(28.0));
}

#[test]
fn color_helpers() {
    let c = Color(0xFF102030);
    assert_eq!(c.with_red(0xAA), Color(0xFFAA2030));
    assert_eq!(c.with_green(0xBB), Color(0xFF10BB30));
    assert_eq!(c.with_blue(0xCC), Color(0xFF1020CC));
}

// --- Flutter syntax -------------------------------------------------------------

struct CopyWithApp;

impl StatelessWidget for CopyWithApp {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            final base = ThemeData(colorScheme: ColorScheme.fromSeed(seedColor: Colors.indigo));
            return MaterialApp(
                theme: base.copyWith(
                    colorScheme: base.colorScheme.copyWith(primary: Colors.red, secondary: Colors.amber),
                    textTheme: base.textTheme.apply(bodyColor: Colors.teal).copyWith(
                        headlineMedium: base.textTheme.headlineMedium.copyWith(fontSize: 40, fontWeight: FontWeight.bold),
                    ),
                ),
                home: const StyledPage(),
            );
        }
    }
}

struct StyledPage;

impl StatelessWidget for StyledPage {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            final theme = Theme.of(context);
            return Scaffold(
                body: Padding(
                    padding: EdgeInsets.all(24).copyWith(top: 48),
                    child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                            Text("Headline", style: theme.textTheme.headlineMedium),
                            Text("Body text"),
                            Text(
                                "Primary, faded",
                                style: theme.textTheme.bodyLarge.copyWith(
                                    color: theme.colorScheme.primary.withValues(alpha: 0.5),
                                    decoration: TextDecoration.underline,
                                ),
                            ),
                            Container(
                                width: 120,
                                height: 40,
                                decoration: BoxDecoration(color: Colors.amber).copyWith(
                                    borderRadius: BorderRadius.circular(12),
                                ),
                            ),
                        ],
                    ),
                ),
            );
        }
    }
}

#[test]
fn flutter_copy_with_syntax() {
    let tester = WidgetTester::new(CopyWithApp);
    let headline = tester.find_text("Headline").unwrap();
    assert!(headline.height >= 39.0, "headline font size 40 from textTheme.copyWith; got {}", headline.height);
    assert!((headline.top - 48.0).abs() < 12.0, "EdgeInsets.all(24).copyWith(top: 48); top = {}", headline.top);
    assert!(tester.has_text("Body text"));
    assert!(tester.has_text("Primary, faded"));
    if let Ok(dir) = std::env::var("CRUST_SCREENSHOTS") {
        tester.screenshot(std::path::Path::new(&dir).join("copy_with.png")).unwrap();
    }
}
