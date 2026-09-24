//! `<Textarea />`.
//!
//! `field-sizing-content min-h-16 w-full rounded-md border bg-transparent
//! px-3 py-2 text-sm shadow-xs`, with the same focus ring and the same invalid
//! state as [`Input`](crate::Input).
//!
//! `field-sizing-content` is the part worth knowing: a shadcn text area grows
//! with what is typed in it rather than sitting at a fixed height with a
//! scrollbar. This one does the same — `rows` is where it starts, and it grows
//! from there unless `max_rows` says to stop.

use std::rc::Rc;

use crust::widgets::*;

use crate::input::Input;

/// `min-h-16`: the height a text area has before anything is typed.
pub const TEXTAREA_MIN_HEIGHT: f32 = 64.0;

/// A shadcn text area: several lines of editable text.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Widget {
/// let message = TextEditingController::new();
/// Textarea::new()
///     .label("Your message")
///     .controller(message.clone())
///     .placeholder("Type your message here.")
///     .rows(3)
///     .into_widget()
/// # }
/// ```
///
/// Enter puts in a new line rather than submitting, the up and down arrows
/// move between lines, and pasting keeps the line breaks it was given — all of
/// which is [`EditableText`] with `max_lines` set to more than one.
pub struct Textarea {
    controller: Option<TextEditingController>,
    placeholder: Option<String>,
    label: Option<String>,
    enabled: bool,
    invalid: bool,
    width: Option<f32>,
    style: Option<TextStyle>,
    rows: usize,
    max_rows: Option<usize>,
    on_changed: Option<ValueChanged<String>>,
}

impl Textarea {
    pub fn new() -> Self {
        Textarea {
            controller: None,
            placeholder: None,
            label: None,
            enabled: true,
            invalid: false,
            width: None,
            style: None,
            rows: 1,
            max_rows: None,
            on_changed: None,
        }
    }

    /// The text this area edits. Without one it keeps its own.
    pub fn controller(mut self, controller: TextEditingController) -> Self {
        self.controller = Some(controller);
        self
    }

    /// `placeholder="Type your message here."`.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// A [`Label`](crate::Label) above the box, spaced the way shadcn's form
    /// components space one.
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// How many lines tall it starts, before anything is typed. It never gets
    /// shorter than `min-h-16` whatever this says.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Stop growing at this many lines and scroll inside instead. Without one
    /// the box grows for as long as the text does, which is what
    /// `field-sizing-content` gives a shadcn text area.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = Some(rows.max(1));
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// `aria-invalid`: the border and the ring turn destructive.
    pub fn invalid(mut self) -> Self {
        self.invalid = true;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Overrides the text style — merged over the theme's, not instead of it.
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub fn on_changed(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

impl Default for Textarea {
    fn default() -> Self {
        Textarea::new()
    }
}

impl StatelessWidget for Textarea {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        // The chrome is an input's — the same border, fill, ring and label —
        // so it is an input, told to hold more than one line.
        let mut input = Input::new().lines(self.rows, self.max_rows, TEXTAREA_MIN_HEIGHT).enabled(self.enabled);
        if let Some(controller) = &self.controller {
            input = input.controller(controller.clone());
        }
        if let Some(placeholder) = &self.placeholder {
            input = input.placeholder(placeholder.clone());
        }
        if let Some(label) = &self.label {
            input = input.label(label.clone());
        }
        if let Some(width) = self.width {
            input = input.width(width);
        }
        if let Some(style) = self.style {
            input = input.style(style);
        }
        if self.invalid {
            input = input.invalid();
        }
        if let Some(on_changed) = &self.on_changed {
            let on_changed = on_changed.clone();
            input = input.on_changed(move |text| on_changed(text));
        }
        input.into_widget()
    }
}
