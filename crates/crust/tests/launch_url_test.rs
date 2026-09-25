//! Opening a link, and — mostly — refusing to.
//!
//! A link in someone else's README is not to be trusted with whatever the
//! platform would do with `file:` or `javascript:`, so the refusals are the
//! part worth testing.

use crust::services::{clear_launched, launch_url, launched_urls};
use crust::testing::WidgetTester;
use crust::widgets::*;

/// One frame, which is what turns on the isolation that keeps a browser from
/// opening on whoever is running the tests.
fn isolated() {
    let mut tester = WidgetTester::new(Text::new("x"));
    tester.pump();
    clear_launched();
}

#[test]
fn an_http_link_is_handed_over() {
    isolated();
    assert!(launch_url("https://crustpack.store"));
    assert!(launch_url("http://example.com/a?b=c#d"));
    assert!(launch_url("mailto:someone@example.com"));
    assert_eq!(
        launched_urls(),
        vec!["https://crustpack.store", "http://example.com/a?b=c#d", "mailto:someone@example.com"]
    );
}

#[test]
fn anything_that_is_not_a_link_in_prose_is_refused() {
    isolated();
    for url in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "ftp://example.com",
        "",
        "example.com",
        "   ",
    ] {
        assert!(!launch_url(url), "{url:?} should have been refused");
    }
    assert!(launched_urls().is_empty(), "and none of them reached the platform: {:?}", launched_urls());
}

#[test]
fn the_scheme_is_matched_however_it_was_typed() {
    isolated();
    assert!(launch_url("HTTPS://example.com"));
    assert!(launch_url("  https://example.com/spaced  "));
    // Upper case does not sneak a refused scheme through either.
    assert!(!launch_url("JavaScript:alert(1)"));
}

#[test]
fn a_url_with_something_shell_shaped_in_it_is_still_just_a_url() {
    // It goes to the platform as one argument, never through a shell, so
    // there is nothing here to interpret.
    isolated();
    assert!(launch_url("https://example.com/?q=%22%3B%20rm%20-rf%20%2F"));
    assert_eq!(launched_urls().len(), 1);
}
