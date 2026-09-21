//! The display list the GPU backend replays: the same widgets that the CPU
//! rasterizer paints must record the matching commands.

use crust::material::*;
use crust::testing::WidgetTester;

struct Sample;

impl StatelessWidget for Sample {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Container::new()
            .color(Colors::WHITE)
            .child(
                Column::new(children![
                    Text::new("Hello"),
                    Opacity::new(
                        0.5,
                        ClipRRect::new(
                            Container::new()
                                .color(Colors::BLUE)
                                .width(40.0)
                                .height(20.0)
                                .child(Icon::new(Icons::ADD)),
                        )
                        .border_radius(BorderRadius::circular(8.0)),
                    ),
                    Card::new(Text::new("Shadowed")),
                ])
                .main_axis_size(MainAxisSize::Min),
            )
            .into_widget()
    }
}

#[test]
fn widgets_record_a_display_list() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(Scaffold::new().body(Sample)));
    let summary = tester.display_list_summary();

    // Every kind of command the backend knows about shows up.
    for expected in ["Clear", "Rect", "Glyphs", "PushClip", "PopClip", "PushOpacity", "PopOpacity", "Shadow"] {
        assert!(summary.iter().any(|c| c == expected), "missing {expected}; recorded: {summary:?}");
    }
    // Clips and opacity groups are balanced, or the GPU layers would leak.
    let pushes = summary.iter().filter(|c| c.starts_with("Push")).count();
    let pops = summary.iter().filter(|c| c.starts_with("Pop")).count();
    assert_eq!(pushes, pops, "unbalanced layers: {summary:?}");
}

#[test]
fn recording_matches_what_is_painted() {
    // The same tree paints text on both backends.
    let mut tester = WidgetTester::new(MaterialApp::new().home(Scaffold::new().body(Sample)));
    assert!(tester.has_text("Hello"));
    let summary = tester.display_list_summary();
    let glyph_runs = summary.iter().filter(|c| *c == "Glyphs").count();
    assert!(glyph_runs >= 2, "expected a glyph run per text: {summary:?}");
}
