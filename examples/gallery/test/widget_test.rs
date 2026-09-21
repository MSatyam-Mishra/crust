//! A basic widget test, like Flutter's test/widget_test.dart.
//!
//! The WidgetTester builds your app without opening a window, so you can tap
//! widgets, enter text and check what is on screen. Run it with `crust test`.

#[path = "../lib/main.rs"]
#[allow(dead_code, unused_attributes)]
mod app;

use crust::testing::WidgetTester;

#[test]
fn the_gallery_opens() {
    let tester = WidgetTester::new(app::GalleryApp);
    assert!(tester.has_text("Crust Gallery"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("Load users"));
    assert!(tester.has_text("Photo"));
}
