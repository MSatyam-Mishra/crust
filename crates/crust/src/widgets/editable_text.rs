//! Editable single-line text, its controller, and text selection.
//!
//! Selection works the way it does everywhere else: drag to select, double
//! press for a word, triple press for everything, shift with the arrow keys to
//! extend, and Ctrl/Cmd + A/C/X/V for select-all, copy, cut and paste.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{mark_needs_build, BuildContext, ElementId, RenderObjectWidget, ValueChanged};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::input::{KeyEvent, LogicalKey};
use crate::render::{HitTarget, HitTestResult, RenderObject, TextSelectionHandlers};
use crate::services::Clipboard;
use crate::text::{measure_text, TextLayout, TextStyle};

/// A range of selected characters, like Flutter's `TextSelection`.
///
/// `base` is where the selection was anchored and `extent` is where the caret
/// is now, so `base` may come after `extent` when selecting backwards. A
/// selection with `base == extent` is just a caret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextSelection {
    pub base: usize,
    pub extent: usize,
}

impl TextSelection {
    /// A caret (an empty selection) at `offset`.
    pub fn collapsed(offset: usize) -> TextSelection {
        TextSelection { base: offset, extent: offset }
    }

    pub fn new(base: usize, extent: usize) -> TextSelection {
        TextSelection { base, extent }
    }

    pub fn is_collapsed(&self) -> bool {
        self.base == self.extent
    }

    /// The lower end of the range, whichever way round it was made.
    pub fn start(&self) -> usize {
        self.base.min(self.extent)
    }

    /// The upper end of the range.
    pub fn end(&self) -> usize {
        self.base.max(self.extent)
    }

    pub fn len(&self) -> usize {
        self.end() - self.start()
    }

    pub fn is_empty(&self) -> bool {
        self.is_collapsed()
    }

    fn clamped(self, len: usize) -> TextSelection {
        TextSelection { base: self.base.min(len), extent: self.extent.min(len) }
    }
}

#[derive(Default)]
struct EditingValue {
    text: String,
    selection: TextSelection,
    /// The characters an input method is still working on — the letters
    /// underlined while a Japanese or Chinese keyboard turns them into a word,
    /// or a suggestion a phone keyboard has not settled on yet. `None` when
    /// there is nothing in flight.
    composing: Option<TextRange>,
}

impl EditingValue {
    fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// What the next piece of input method text replaces: whatever is being
    /// composed, or the selection, or nothing (an insertion at the caret).
    fn replacement_range(&self) -> TextRange {
        let len = self.len();
        if let Some(composing) = self.composing {
            return composing.clamped(len);
        }
        let selection = self.selection.clamped(len);
        TextRange::new(selection.start(), selection.end())
    }

    /// Replaces a range of characters with `text`.
    fn replace_range(&mut self, range: TextRange, text: &str) {
        let range = range.clamped(self.len());
        let (from, to) = (self.byte_at(range.start), self.byte_at(range.end));
        self.text.replace_range(from..to, text);
    }

    /// Byte index of character `index` (the end of the string when past it).
    fn byte_at(&self, index: usize) -> usize {
        self.text.char_indices().nth(index).map(|(b, _)| b).unwrap_or(self.text.len())
    }

    fn selected_text(&self) -> String {
        let s = self.selection.clamped(self.len());
        self.text[self.byte_at(s.start())..self.byte_at(s.end())].to_string()
    }

    /// Removes the selected range, leaving the caret at its start. Returns
    /// whether anything was removed.
    fn delete_selection(&mut self) -> bool {
        let s = self.selection.clamped(self.len());
        if s.is_collapsed() {
            return false;
        }
        let (from, to) = (self.byte_at(s.start()), self.byte_at(s.end()));
        self.text.replace_range(from..to, "");
        self.selection = TextSelection::collapsed(s.start());
        true
    }

    /// Replaces the selection (or inserts at the caret) with `insert`.
    fn replace_selection(&mut self, insert: &str) {
        self.delete_selection();
        let at = self.byte_at(self.selection.extent);
        self.text.insert_str(at, insert);
        let caret = self.selection.extent + insert.chars().count();
        self.selection = TextSelection::collapsed(caret);
    }

    /// Moves the caret to `to`, keeping the anchor when `extending`.
    fn move_caret(&mut self, to: usize, extending: bool) {
        let to = to.min(self.len());
        self.selection = if extending {
            TextSelection { base: self.selection.base, extent: to }
        } else {
            TextSelection::collapsed(to)
        };
    }

    /// The word around `index`, as a (start, end) character range. A press in
    /// whitespace selects the run of whitespace instead.
    fn word_at(&self, index: usize) -> (usize, usize) {
        let chars: Vec<char> = self.text.chars().collect();
        if chars.is_empty() {
            return (0, 0);
        }
        let at = index.min(chars.len() - 1);
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let same = |c: char| if is_word(chars[at]) { is_word(c) } else { !is_word(c) };
        let mut start = at;
        while start > 0 && same(chars[start - 1]) {
            start -= 1;
        }
        let mut end = at + 1;
        while end < chars.len() && same(chars[end]) {
            end += 1;
        }
        (start, end)
    }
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
        TextEditingController {
            value: Rc::new(RefCell::new(EditingValue { text, selection: TextSelection::collapsed(caret), composing: None })),
        }
    }

    pub fn text(&self) -> String {
        self.value.borrow().text.clone()
    }

    pub fn set_text(&self, text: impl Into<String>) {
        let mut v = self.value.borrow_mut();
        v.text = text.into();
        let len = v.len();
        v.selection = TextSelection::collapsed(len);
        drop(v);
        mark_needs_build();
    }

    pub fn clear(&self) {
        self.set_text("");
    }

    /// The current selection, like Flutter's `controller.selection`.
    pub fn selection(&self) -> TextSelection {
        let v = self.value.borrow();
        v.selection.clamped(v.len())
    }

    pub fn set_selection(&self, selection: TextSelection) {
        let mut v = self.value.borrow_mut();
        let len = v.len();
        v.selection = selection.clamped(len);
        drop(v);
        mark_needs_build();
    }

    /// The selected substring; empty when the selection is just a caret.
    /// What an input method is still working on, if anything.
    pub fn composing(&self) -> Option<TextRange> {
        let value = self.value.borrow();
        value.composing.map(|range| range.clamped(value.len()))
    }

    /// Replaces the text an input method is composing — the underlined letters
    /// a keyboard shows while it works out what you meant. `cursor` is where
    /// the caret goes, counted from the start of `text`.
    ///
    /// This is what Android's `setComposingText` and the equivalent on other
    /// platforms do; call [`TextEditingController::commit_text`] to settle it.
    pub fn set_composing_text(&self, text: &str, cursor: i32) {
        {
            let mut value = self.value.borrow_mut();
            let range = value.replacement_range();
            let start = range.start;
            value.replace_range(range, text);
            let composing_len = text.chars().count();
            value.composing = (composing_len > 0).then_some(TextRange::new(start, start + composing_len));
            let caret = if cursor > 0 {
                start + composing_len + (cursor as usize - 1).min(usize::MAX)
            } else {
                start.saturating_sub((-cursor) as usize)
            };
            let caret = caret.min(value.len());
            value.selection = TextSelection::collapsed(caret);
        }
        mark_needs_build();
    }

    /// Settles what was being composed, or inserts `text` at the caret when
    /// nothing was. Android's `commitText`.
    pub fn commit_text(&self, text: &str) {
        {
            let mut value = self.value.borrow_mut();
            let range = value.replacement_range();
            let start = range.start;
            value.replace_range(range, text);
            value.composing = None;
            let caret = (start + text.chars().count()).min(value.len());
            value.selection = TextSelection::collapsed(caret);
        }
        mark_needs_build();
    }

    /// Stops composing and leaves the text as it is: the keyboard gave up on
    /// the word, or focus moved away.
    pub fn end_composing(&self) {
        self.value.borrow_mut().composing = None;
        mark_needs_build();
    }

    /// Deletes characters either side of the caret, which is how a keyboard
    /// backspaces through text it did not itself compose.
    pub fn delete_surrounding_text(&self, before: usize, after: usize) {
        {
            let mut value = self.value.borrow_mut();
            let len = value.len();
            let caret = value.selection.clamped(len).start();
            let start = caret.saturating_sub(before);
            let end = (caret + after).min(len);
            value.replace_range(TextRange::new(start, end), "");
            value.composing = None;
            value.selection = TextSelection::collapsed(start);
        }
        mark_needs_build();
    }

    pub fn selected_text(&self) -> String {
        self.value.borrow().selected_text()
    }

    /// Selects everything — what Ctrl/Cmd + A does.
    pub fn select_all(&self) {
        let len = self.value.borrow().len();
        self.set_selection(TextSelection::new(0, len));
    }

    /// Copies the selection to the clipboard. Returns `false` if nothing was selected.
    pub fn copy(&self) -> bool {
        let text = self.selected_text();
        if text.is_empty() {
            return false;
        }
        Clipboard::set_data(text);
        true
    }

    /// Copies the selection and removes it.
    pub fn cut(&self) -> bool {
        if !self.copy() {
            return false;
        }
        self.value.borrow_mut().delete_selection();
        mark_needs_build();
        true
    }

    /// Replaces the selection with the clipboard's text.
    pub fn paste(&self) -> bool {
        let Some(text) = Clipboard::get_data().filter(|t| !t.is_empty()) else { return false };
        // A pasted newline would break a single-line field.
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if text.is_empty() {
            return false;
        }
        self.value.borrow_mut().replace_selection(&text);
        mark_needs_build();
        true
    }

    /// Selects the word under `index`.
    fn select_word_at(&self, index: usize) {
        let mut v = self.value.borrow_mut();
        let (start, end) = v.word_at(index);
        v.selection = TextSelection::new(start, end);
    }

    fn apply(&self, event: &KeyEvent) -> KeyOutcome {
        // Ctrl on Windows and Linux, Cmd on macOS.
        if event.ctrl || event.meta {
            let key = match &event.key {
                LogicalKey::Character(c) => c.to_lowercase(),
                _ => String::new(),
            };
            return match key.as_str() {
                "a" => {
                    self.select_all();
                    KeyOutcome::Moved
                }
                "c" => {
                    self.copy();
                    KeyOutcome::Moved
                }
                "x" => {
                    if self.cut() {
                        KeyOutcome::Changed
                    } else {
                        KeyOutcome::Ignored
                    }
                }
                "v" => {
                    if self.paste() {
                        KeyOutcome::Changed
                    } else {
                        KeyOutcome::Ignored
                    }
                }
                _ => KeyOutcome::Ignored,
            };
        }

        let mut v = self.value.borrow_mut();
        // A key press settles whatever an input method was composing.
        v.composing = None;
        let len = v.len();
        v.selection = v.selection.clamped(len);
        let selection = v.selection;
        let shift = event.shift;
        match &event.key {
            LogicalKey::Backspace => {
                if v.delete_selection() {
                    return KeyOutcome::Changed;
                }
                if selection.extent == 0 {
                    return KeyOutcome::Ignored;
                }
                let b = v.byte_at(selection.extent - 1);
                v.text.remove(b);
                v.selection = TextSelection::collapsed(selection.extent - 1);
                KeyOutcome::Changed
            }
            LogicalKey::Delete => {
                if v.delete_selection() {
                    return KeyOutcome::Changed;
                }
                if selection.extent >= len {
                    return KeyOutcome::Ignored;
                }
                let b = v.byte_at(selection.extent);
                v.text.remove(b);
                KeyOutcome::Changed
            }
            LogicalKey::ArrowLeft => {
                // Without shift, a left arrow collapses a selection to its start.
                let to = if !shift && !selection.is_collapsed() {
                    selection.start()
                } else {
                    selection.extent.saturating_sub(1)
                };
                v.move_caret(to, shift);
                KeyOutcome::Moved
            }
            LogicalKey::ArrowRight => {
                let to = if !shift && !selection.is_collapsed() { selection.end() } else { selection.extent + 1 };
                v.move_caret(to, shift);
                KeyOutcome::Moved
            }
            LogicalKey::Home => {
                v.move_caret(0, shift);
                KeyOutcome::Moved
            }
            LogicalKey::End => {
                v.move_caret(len, shift);
                KeyOutcome::Moved
            }
            LogicalKey::Enter => KeyOutcome::Submitted,
            _ => {
                let Some(text) = &event.text else { return KeyOutcome::Ignored };
                let typed: String = text.chars().filter(|c| !c.is_control()).collect();
                if typed.is_empty() {
                    return KeyOutcome::Ignored;
                }
                v.replace_selection(&typed);
                KeyOutcome::Changed
            }
        }
    }
}

/// A range of characters, as Flutter's `TextRange`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextRange {
    pub start: usize,
    pub end: usize,
}

impl TextRange {
    pub fn new(start: usize, end: usize) -> TextRange {
        TextRange { start: start.min(end), end: start.max(end) }
    }

    pub fn is_empty(&self) -> bool {
        self.start >= self.end
    }

    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// The same range, kept inside a string of `len` characters.
    pub fn clamped(&self, len: usize) -> TextRange {
        TextRange { start: self.start.min(len), end: self.end.min(len) }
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
    /// Colour of the selection highlight.
    pub selection_color: Color,
}

impl EditableText {
    /// The default Material selection tint.
    pub const DEFAULT_SELECTION_COLOR: Color = Color(0x6633_B5E5);
}

impl RenderObjectWidget for EditableText {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let focus_id = self.focus_id.unwrap_or_else(|| cx.element_id());
        let controller = self.controller.clone();
        let on_changed = self.on_changed.clone();
        let on_submitted = self.on_submitted.clone();
        let key_handler: crate::framework::KeyHandler =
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
            });
        // The engine keeps a weak reference, so the handler lives exactly as
        // long as the render object below.
        cx.register_key_handler(focus_id, &key_handler);

        // The same for input methods: a phone keyboard, or a Chinese or
        // Japanese one, composes text before it is settled.
        let composing = self.controller.clone();
        let changed = self.on_changed.clone();
        let submitted = self.on_submitted.clone();
        let ime_handler: crate::framework::ImeHandler = Rc::new(move |event: &crate::input::ImeEvent| {
            use crate::input::ImeEvent;
            match event {
                ImeEvent::Compose { text, cursor } => composing.set_composing_text(text, *cursor),
                ImeEvent::Commit(text) => {
                    if text == "
" {
                        composing.end_composing();
                        if let Some(cb) = &submitted {
                            cb(composing.text());
                        }
                        return;
                    }
                    composing.commit_text(text);
                }
                ImeEvent::DeleteSurrounding { before, after } => {
                    composing.delete_surrounding_text(*before, *after)
                }
                ImeEvent::Finish => {
                    composing.end_composing();
                    return;
                }
            }
            if let Some(cb) = &changed {
                cb(composing.text());
            }
        });
        cx.register_ime_handler(focus_id, &ime_handler);

        let (text, selection) = {
            let v = self.controller.value.borrow();
            (v.text.clone(), v.selection.clamped(v.len()))
        };
        // An obscured field shows bullets, so selection maths runs on those.
        let shown = if self.obscure_text { "\u{2022}".repeat(text.chars().count()) } else { text };

        let handlers = {
            let start = self.controller.clone();
            let extend = self.controller.clone();
            Rc::new(TextSelectionHandlers {
                on_select_start: Rc::new(move |index, clicks| {
                    match clicks {
                        1 => start.set_selection(TextSelection::collapsed(index)),
                        2 => start.select_word_at(index),
                        _ => start.select_all(),
                    }
                    mark_needs_build();
                }),
                on_select_extend: Rc::new(move |index| {
                    let base = extend.selection().base;
                    extend.set_selection(TextSelection { base, extent: index });
                }),
            })
        };

        Box::new(RenderEditable {
            key_handler,
            ime_handler,
            focus_id,
            focused: cx.shared.focused.get() == Some(focus_id),
            text: shown,
            selection,
            style: self.style,
            cursor_color: self.cursor_color,
            selection_color: self.selection_color,
            hint: self.hint_text.clone(),
            hint_style: self.hint_style,
            handlers,
            composing: self.controller.composing(),
            line: None,
            scroll: Cell::new(0.0),
            size: Size::ZERO,
        })
    }
}

struct RenderEditable {
    /// Keeps the keyboard handler alive: the engine holds it weakly, so it
    /// stops receiving keys as soon as this render object is gone.
    #[allow(dead_code)]
    key_handler: crate::framework::KeyHandler,
    /// Keeps the input method handler alive for as long as this field exists.
    #[allow(dead_code)]
    ime_handler: crate::framework::ImeHandler,
    focus_id: ElementId,
    focused: bool,
    text: String,
    selection: TextSelection,
    style: TextStyle,
    cursor_color: Color,
    selection_color: Color,
    hint: Option<String>,
    hint_style: TextStyle,
    handlers: Rc<TextSelectionHandlers>,
    /// What an input method is still working on, drawn underlined.
    composing: Option<TextRange>,
    line: Option<TextLayout>,
    /// Horizontal scroll from the last paint, so hit testing agrees with what
    /// is actually on screen.
    scroll: Cell<f32>,
    size: Size,
}

impl RenderEditable {
    /// Distance from the start of the text to the left edge of character `index`.
    fn x_of(&self, index: usize) -> f32 {
        let prefix: String = self.text.chars().take(index).collect();
        measure_text(&prefix, &self.style)
    }

    /// How far the text is scrolled so the caret stays in view.
    fn scroll_for_caret(&self) -> f32 {
        (self.x_of(self.selection.extent) - self.size.width + 2.0).max(0.0)
    }

    /// The character boundary nearest to `x` (in this object's coordinates).
    fn index_at(&self, x: f32) -> usize {
        let target = x + self.scroll.get();
        let count = self.text.chars().count();
        // Character widths vary, so walk the boundaries and take the nearest.
        // Text runs left to right, so the distance stops shrinking once passed.
        let mut best = 0;
        let mut best_distance = f32::INFINITY;
        for i in 0..=count {
            let distance = (self.x_of(i) - target).abs();
            if distance < best_distance {
                best_distance = distance;
                best = i;
            } else {
                break;
            }
        }
        best
    }
}

impl RenderObject for RenderEditable {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let layout =
            TextLayout::new(if self.text.is_empty() { " " } else { &self.text }, &self.style, f32::INFINITY, Some(1));
        let width = if c.has_bounded_width() { c.max_width } else { layout.size.width + 2.0 };
        self.size = c.constrain(Size::new(width, layout.line_height.ceil()));
        self.line = Some(layout);
        // Hit testing happens before the first paint, so fix the scroll now.
        self.scroll.set(self.scroll_for_caret());
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let Some(line) = &self.line else { return };
        let scroll = self.scroll_for_caret();
        self.scroll.set(scroll);
        let bounds = Rect::from_offset_size(offset, self.size);
        canvas.push_clip(bounds.inflate(1.0));
        let baseline = offset.dy + line.baseline;

        // The highlight goes under the glyphs.
        if self.focused && !self.selection.is_collapsed() {
            let from = offset.dx + self.x_of(self.selection.start()) - scroll;
            let to = offset.dx + self.x_of(self.selection.end()) - scroll;
            canvas.draw_rect(
                Rect::from_ltwh(from, offset.dy, (to - from).max(1.0), line.line_height),
                self.selection_color,
            );
        }

        if self.text.is_empty() {
            if let Some(hint) = &self.hint {
                canvas.draw_text_run(hint, offset.dx, baseline, &self.hint_style, self.hint_style.resolved_color());
            }
        } else {
            canvas.draw_text_run(&self.text, offset.dx - scroll, baseline, &self.style, self.style.resolved_color());
        }

        // Text an input method has not settled on yet is underlined, which is
        // how every platform shows that it is still being worked out.
        if let Some(composing) = self.composing {
            let composing = composing.clamped(self.text.chars().count());
            if !composing.is_empty() {
                let from = offset.dx + self.x_of(composing.start) - scroll;
                let to = offset.dx + self.x_of(composing.end) - scroll;
                canvas.draw_rect(
                    Rect::from_ltwh(from, offset.dy + line.line_height - 2.0, (to - from).max(1.0), 1.5),
                    self.style.resolved_color(),
                );
            }
        }

        // A caret is only drawn for a collapsed selection, as elsewhere.
        if self.focused && self.selection.is_collapsed() {
            let x = offset.dx + self.x_of(self.selection.extent) - scroll;
            canvas.draw_rect(Rect::from_ltwh(x, offset.dy + 1.0, 2.0, line.line_height - 2.0), self.cursor_color);
        }
        canvas.pop_clip();
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size.contains(position) {
            return false;
        }
        result.add(self.focus_id, HitTarget::Text(self.index_at(position.dx), self.handlers.clone()));
        result.add(self.focus_id, HitTarget::Focus);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str, base: usize, extent: usize) -> EditingValue {
        EditingValue { text: text.to_string(), selection: TextSelection::new(base, extent), composing: None }
    }

    #[test]
    fn a_selection_knows_its_ends_whichever_way_it_was_made() {
        let forwards = TextSelection::new(2, 7);
        let backwards = TextSelection::new(7, 2);
        assert_eq!((forwards.start(), forwards.end()), (2, 7));
        assert_eq!((backwards.start(), backwards.end()), (2, 7));
        assert_eq!(backwards.len(), 5);
        assert!(TextSelection::collapsed(3).is_collapsed());
    }

    #[test]
    fn selected_text_reads_the_range() {
        assert_eq!(value("hello world", 6, 11).selected_text(), "world");
        assert_eq!(value("hello world", 11, 6).selected_text(), "world");
        assert_eq!(value("hello world", 3, 3).selected_text(), "");
    }

    #[test]
    fn typing_over_a_selection_replaces_it() {
        let mut v = value("hello world", 6, 11);
        v.replace_selection("there");
        assert_eq!(v.text, "hello there");
        assert_eq!(v.selection, TextSelection::collapsed(11));
    }

    #[test]
    fn deleting_a_selection_leaves_a_caret_at_its_start() {
        let mut v = value("abcdef", 4, 1);
        assert!(v.delete_selection());
        assert_eq!(v.text, "aef");
        assert_eq!(v.selection, TextSelection::collapsed(1));
        // Nothing selected: nothing to delete.
        assert!(!v.delete_selection());
    }

    #[test]
    fn selection_survives_multi_byte_characters() {
        let mut v = value("héllo wörld", 6, 11);
        assert_eq!(v.selected_text(), "wörld");
        v.replace_selection("ok");
        assert_eq!(v.text, "héllo ok");
    }

    #[test]
    fn double_pressing_picks_out_a_word() {
        let v = value("hello brave world", 0, 0);
        assert_eq!(v.word_at(7), (6, 11), "should be 'brave'");
        assert_eq!(v.word_at(0), (0, 5), "should be 'hello'");
        // A press in the space between words selects the whitespace run.
        assert_eq!(v.word_at(5), (5, 6));
    }

    #[test]
    fn word_selection_on_empty_text_is_empty() {
        assert_eq!(value("", 0, 0).word_at(0), (0, 0));
    }

    #[test]
    fn moving_the_caret_can_extend_or_collapse() {
        let mut v = value("abcdef", 1, 1);
        v.move_caret(4, true);
        assert_eq!(v.selection, TextSelection::new(1, 4));
        v.move_caret(2, false);
        assert_eq!(v.selection, TextSelection::collapsed(2));
        // Never past the end of the text.
        v.move_caret(99, false);
        assert_eq!(v.selection, TextSelection::collapsed(6));
    }

    #[test]
    fn a_selection_past_the_end_is_clamped() {
        let v = value("abc", 0, 99);
        assert_eq!(v.selected_text(), "abc");
    }
}
