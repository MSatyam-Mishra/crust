//! Editable single-line text and its controller.

use std::cell::RefCell;
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{mark_needs_build, BuildContext, ElementId, RenderObjectWidget, ValueChanged};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::input::{KeyEvent, LogicalKey};
use crate::render::{HitTarget, HitTestResult, RenderObject};
use crate::text::{measure_text, TextLayout, TextStyle};

#[derive(Default)]
struct EditingValue {
    text: String,
    /// Caret position, in characters.
    caret: usize,
}

/// Controls the text of a `TextField`, like Flutter's `TextEditingController`.
/// Cloning gives another handle to the same text.
#[derive(Clone, Default)]
pub struct TextEditingController {
    value: Rc<RefCell<EditingValue>>,
}

impl TextEditingController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let caret = text.chars().count();
        TextEditingController { value: Rc::new(RefCell::new(EditingValue { text, caret })) }
    }

    pub fn text(&self) -> String {
        self.value.borrow().text.clone()
    }

    pub fn set_text(&self, text: impl Into<String>) {
        let mut v = self.value.borrow_mut();
        v.text = text.into();
        v.caret = v.text.chars().count();
        mark_needs_build();
    }

    pub fn clear(&self) {
        self.set_text("");
    }

    fn apply(&self, event: &KeyEvent) -> KeyOutcome {
        let mut v = self.value.borrow_mut();
        let len = v.text.chars().count();
        v.caret = v.caret.min(len);
        let byte_at = |s: &str, ci: usize| s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len());
        match &event.key {
            LogicalKey::Backspace if v.caret > 0 => {
                let b = byte_at(&v.text, v.caret - 1);
                v.text.remove(b);
                v.caret -= 1;
                KeyOutcome::Changed
            }
            LogicalKey::Delete if v.caret < len => {
                let b = byte_at(&v.text, v.caret);
                v.text.remove(b);
                KeyOutcome::Changed
            }
            LogicalKey::ArrowLeft => {
                v.caret = v.caret.saturating_sub(1);
                KeyOutcome::Moved
            }
            LogicalKey::ArrowRight => {
                v.caret = (v.caret + 1).min(len);
                KeyOutcome::Moved
            }
            LogicalKey::Home => {
                v.caret = 0;
                KeyOutcome::Moved
            }
            LogicalKey::End => {
                v.caret = len;
                KeyOutcome::Moved
            }
            LogicalKey::Enter => KeyOutcome::Submitted,
            _ => {
                if event.ctrl || event.meta {
                    return KeyOutcome::Ignored;
                }
                let Some(text) = &event.text else { return KeyOutcome::Ignored };
                let mut inserted = false;
                for c in text.chars().filter(|c| !c.is_control()) {
                    let b = byte_at(&v.text, v.caret);
                    v.text.insert(b, c);
                    v.caret += 1;
                    inserted = true;
                }
                if inserted { KeyOutcome::Changed } else { KeyOutcome::Ignored }
            }
        }
    }
}

enum KeyOutcome {
    Ignored,
    Moved,
    Changed,
    Submitted,
}

/// The low-level editable text primitive used by `TextField`.
pub struct EditableText {
    pub controller: TextEditingController,
    pub style: TextStyle,
    pub cursor_color: Color,
    pub hint_text: Option<String>,
    pub hint_style: TextStyle,
    pub obscure_text: bool,
    pub on_changed: Option<ValueChanged<String>>,
    pub on_submitted: Option<ValueChanged<String>>,
    /// Element that owns focus for this field (defaults to this widget's own element).
    pub focus_id: Option<ElementId>,
}

impl RenderObjectWidget for EditableText {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let focus_id = self.focus_id.unwrap_or_else(|| cx.element_id());
        let controller = self.controller.clone();
        let on_changed = self.on_changed.clone();
        let on_submitted = self.on_submitted.clone();
        cx.register_key_handler(
            focus_id,
            Rc::new(move |event: &KeyEvent| match controller.apply(event) {
                KeyOutcome::Ignored => {}
                KeyOutcome::Moved => mark_needs_build(),
                KeyOutcome::Changed => {
                    mark_needs_build();
                    if let Some(cb) = &on_changed {
                        cb(controller.text());
                    }
                }
                KeyOutcome::Submitted => {
                    if let Some(cb) = &on_submitted {
                        cb(controller.text());
                    }
                }
            }),
        );
        let (text, caret) = {
            let v = self.controller.value.borrow();
            (v.text.clone(), v.caret)
        };
        let shown = if self.obscure_text { "•".repeat(text.chars().count()) } else { text };
        Box::new(RenderEditable {
            focus_id,
            focused: cx.shared.focused.get() == Some(focus_id),
            text: shown,
            caret,
            style: self.style,
            cursor_color: self.cursor_color,
            hint: self.hint_text.clone(),
            hint_style: self.hint_style,
            line: None,
            size: Size::ZERO,
        })
    }
}

struct RenderEditable {
    focus_id: ElementId,
    focused: bool,
    text: String,
    caret: usize,
    style: TextStyle,
    cursor_color: Color,
    hint: Option<String>,
    hint_style: TextStyle,
    line: Option<TextLayout>,
    size: Size,
}

impl RenderObject for RenderEditable {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let layout = TextLayout::new(if self.text.is_empty() { " " } else { &self.text }, &self.style, f32::INFINITY, Some(1));
        let width = if c.has_bounded_width() { c.max_width } else { layout.size.width + 2.0 };
        self.size = c.constrain(Size::new(width, layout.line_height.ceil()));
        self.line = Some(layout);
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let Some(line) = &self.line else { return };
        let caret_prefix: String = self.text.chars().take(self.caret).collect();
        let caret_x = measure_text(&caret_prefix, &self.style);
        // Scroll horizontally so the caret stays visible.
        let scroll = (caret_x - self.size.width + 2.0).max(0.0);
        let bounds = Rect::from_offset_size(offset, self.size);
        canvas.push_clip(bounds.inflate(1.0));
        let baseline = offset.dy + line.baseline;
        if self.text.is_empty() {
            if let Some(hint) = &self.hint {
                canvas.draw_text_run(hint, offset.dx, baseline, &self.hint_style, self.hint_style.resolved_color());
            }
        } else {
            canvas.draw_text_run(&self.text, offset.dx - scroll, baseline, &self.style, self.style.resolved_color());
        }
        if self.focused {
            let x = offset.dx + caret_x - scroll;
            canvas.draw_rect(Rect::from_ltwh(x, offset.dy + 1.0, 2.0, line.line_height - 2.0), self.cursor_color);
        }
        canvas.pop_clip();
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if self.size.contains(position) {
            result.add(self.focus_id, HitTarget::Focus);
            true
        } else {
            false
        }
    }
}
