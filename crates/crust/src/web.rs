//! Running in a browser.
//!
//! A Crust app on the web is a WebAssembly module that draws into a canvas.
//! `#[crust::main]` exports a start function the page calls; this sets the page
//! up before the app runs.

/// Prepares the page: panics are reported to the browser's console instead of
/// vanishing, and the canvas is given the whole window.
pub fn start() {
    set_panic_hook();
    fill_the_page();
}

/// Panics reach the console, and the one a browser causes by itself — an app
/// asking for the time — says what to do about it.
fn set_panic_hook() {
    console_error_panic_hook::set_once();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.to_string();
        if message.contains("time not implemented") || message.contains("sys/time/unsupported.rs") {
            crate::debug_print(
                "crust: a page gives WebAssembly no system clock, so `std::time::Instant` panics                  here. Use `crust::time::Instant`, which is in the prelude and works everywhere.",
            );
        }
        previous(info);
    }));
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

thread_local! {
    /// The canvas and its 2D context, looked up once: fetching them from the
    /// page every frame costs more than drawing does.
    static TARGET: std::cell::RefCell<Option<(web_sys::HtmlCanvasElement, web_sys::CanvasRenderingContext2d)>> =
        const { std::cell::RefCell::new(None) };
}

/// Puts a painted frame on the page, and says whether it managed to.
///
/// The portable path copies the frame into a buffer of its own, converts every
/// pixel into it, and then builds a second screen-sized buffer to hand to the
/// canvas. A frame is already laid out the way `ImageData` wants it — red,
/// green, blue, alpha — so it can go to the canvas as it is.
pub(crate) fn present(window: &winit::window::Window, pixels: &[u8], width: u32, height: u32) -> bool {
    use winit::platform::web::WindowExtWebSys;
    if pixels.len() != (width as usize) * (height as usize) * 4 {
        return false;
    }
    TARGET.with(|target| {
        let mut target = target.borrow_mut();
        if target.is_none() {
            let canvas = match window.canvas() {
                Some(canvas) => canvas,
                None => return false,
            };
            let context = canvas
                .get_context("2d")
                .ok()
                .flatten()
                .and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok());
            match context {
                Some(context) => *target = Some((canvas, context)),
                None => return false,
            }
        }
        let Some((canvas, context)) = target.as_ref() else { return false };
        // The canvas holds as many pixels as the frame has; the page stretches
        // it to the size the layout gave it.
        if canvas.width() != width {
            canvas.set_width(width);
        }
        if canvas.height() != height {
            canvas.set_height(height);
        }
        let data = web_sys::ImageData::new_with_u8_clamped_array_and_sh(
            wasm_bindgen::Clamped(pixels),
            width,
            height,
        );
        match data {
            Ok(data) => context.put_image_data(&data, 0.0, 0.0).is_ok(),
            // Shared memory cannot back an `ImageData`; the portable path can
            // still draw the frame.
            Err(_) => false,
        }
    })
}
