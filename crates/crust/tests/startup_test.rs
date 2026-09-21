//! What an app pays before it can draw anything.
//!
//! Opening a font is the first thing every app does, and it used to be the
//! slowest: a parser that read the whole file. Fonts are now read as they are
//! used, so this should be quick.

use std::time::Instant;

use crust::material::TextStyle;
use crust::text::measure_text;

#[test]
fn the_first_text_an_app_measures_is_quick() {
    let started = Instant::now();
    let width = measure_text("Hello", &TextStyle::new().font_size(14.0));
    let first_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(width > 0.0);

    let again = Instant::now();
    let _ = measure_text("Hello again", &TextStyle::new().font_size(14.0));
    let again_ms = again.elapsed().as_secs_f64() * 1000.0;

    println!("first measure {first_ms:.1} ms, second {again_ms:.3} ms");
    // Opening the system font, shaping a word and measuring it: this is on the
    // path to an app's first frame, so it has to stay small.
    assert!(first_ms < 25.0, "the first text took {first_ms:.1} ms");
}

/// A clock and a print an app can use on every platform, including a page,
/// where `std::time::Instant` panics and `println!` goes nowhere.
mod portable {
    use crust::material::*;

    #[test]
    fn the_clock_and_the_print_work_here_too() {
        // `Instant` comes from the prelude, and is the one that also works in
        // a browser.
        let started = Instant::now();
        crust::debug_print!("started at {started:?}");
        assert!(started.elapsed() < crust::time::Duration::from_secs(5));
    }
}
