//! Running in a browser.
//!
//! A Crust app on the web is a WebAssembly module that draws into a canvas.
//! `#[crust::main]` exports a start function the page calls; this sets the page
//! up before the app runs.

/// Prepares the page: panics are reported to the browser's console instead of
/// vanishing, and the canvas is given the whole window.
pub fn start() {
    console_error_panic_hook::set_once();
    fill_the_page();
}

/// A canvas has a fixed size unless told otherwise; an app should fill the tab.
fn fill_the_page() {
    let Some(window) = web_sys::window() else { return };
    let Some(document) = window.document() else { return };
    let Some(body) = document.body() else { return };
    let _ = body.style().set_property("margin", "0");
    let _ = body.style().set_property("overflow", "hidden");
    if let Some(element) = document.document_element() {
        if let Some(html) = element.dyn_ref::<web_sys::HtmlElement>() {
            let _ = html.style().set_property("height", "100%");
        }
    }
}

/// How big the page is, in CSS pixels. A canvas keeps whatever size it was
/// given, so the app follows the window itself.
pub(crate) fn page_size() -> Option<(f64, f64)> {
    let window = web_sys::window()?;
    let width = window.inner_width().ok()?.as_f64()?;
    let height = window.inner_height().ok()?.as_f64()?;
    (width > 0.0 && height > 0.0).then_some((width, height))
}

use wasm_bindgen::JsCast;
