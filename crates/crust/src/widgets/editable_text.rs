//! Editable text, its controller, and text selection.
//!
//! A field is one line by default and grows to many with `max_lines`: that is
//! the whole difference between a text field and a text area. A field with
//! more than one line wraps instead of scrolling sideways, takes a newline
//! from the Enter key rather than submitting, and moves the caret between
//! lines with the up and down arrows.
//!
//! Selection works the way it does everywhere else: drag to select, double
//! press for a word, triple press for everything, shift with the arrow keys to
//! extend, and Ctrl/Cmd + A/C/X/V for select-all, copy, cut and paste.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{
    mark_needs_build, BuildContext, ElementId, IntoWidget, RenderObjectWidget, StatelessWidget, ValueChanged, Widget,
};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::input::{KeyEvent, LogicalKey};
use crate::render::{HitTarget, HitTestResult, RenderObject, TextSelectionHandlers};
use crate::services::Clipboard;
use crate::text::{measure_text, TextLayout, TextOverflow, TextStyle};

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

/// Where the text broke into lines, which is the one thing about editing that
/// depends on how it was drawn. The render object fills this in every time it
/// lays out; the keyboard reads it to move the caret up and down.
///
/// It lives on the controller because a render object is rebuilt on every
/// keystroke, and the column the caret is aiming for has to outlive that.
#[derive(Default)]
struct Wrap {
    /// Character index where each visual line begins.
    starts: Vec<usize>,
    /// Each line as it was laid out, for measuring part of one.
    lines: Vec<String>,
    style: TextStyle,
    /// Whether Enter puts in a newline rather than submitting.
    multiline: bool,
    /// Where the caret is aiming for horizontally while it runs up and down,
    /// so passing through a short line does not pull it left for good.
    goal_x: Cell<Option<f32>>,
}

impl Wrap {
    /// Which visual line character `index` falls on.
    fn line_of(&self, index: usize) -> usize {
        match self.starts.binary_search(&index) {
            Ok(line) => line,
            Err(0) => 0,
            Err(next) => next - 1,
        }
    }

    fn line_text(&self, line: usize) -> &str {
        self.lines.get(line).map(String::as_str).unwrap_or("")
    }

    /// The last character on `line`. The characters a wrap ate — the spaces
    /// before a break, the newline itself — are not on either line, so the
    /// caret stops at the last one that was drawn.
    fn line_end(&self, line: usize) -> usize {
        self.starts.get(line).copied().unwrap_or(0) + self.line_text(line).chars().count()
    }

    /// How far into its line character `index` sits, in pixels.
    fn x_of(&self, index: usize) -> f32 {
        let line = self.line_of(index);
        let start = self.starts.get(line).copied().unwrap_or(0);
        let text = self.line_text(line);
        let prefix: String = text.chars().take(index.saturating_sub(start)).collect();
        measure_text(&prefix, &self.style)
    }

    /// The character on `line` nearest to `x`.
    fn index_at(&self, line: usize, x: f32) -> usize {
        let start = self.starts.get(line).copied().unwrap_or(0);
        let text = self.line_text(line);
        let count = text.chars().count();
        // Characters are not all the same width, so walk the boundaries and
        // take the nearest. Text runs one way, so once the distance stops
        // shrinking it will not shrink again.
        let mut best = 0;
        let mut best_distance = f32::INFINITY;
        for i in 0..=count {
            let prefix: String = text.chars().take(i).collect();
            let distance = (measure_text(&prefix, &self.style) - x).abs();
            if distance < best_distance {
                best_distance = distance;
                best = i;
            } else {
                break;
            }
        }
        start + best
    }
}

/// Controls the text of a `TextField`, like Flutter's `TextEditingController`.
/// Cloning gives another handle to the same text.
///
/// One controller drives one field: it also remembers where that field's text
/// broke into lines, which is what the up and down arrows move along.
#[derive(Clone, Default)]
pub struct TextEditingController {
    value: Rc<RefCell<EditingValue>>,
    wrap: Rc<RefCell<Wrap>>,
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
            wrap: Rc::new(RefCell::new(Wrap::default())),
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
                start + composing_len + (cursor as usize - 1)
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
        // A newline is what was copied when the field has room for one, and
        // has nowhere to go when it has not. Windows sends both characters for
        // one line break, so the carriage return goes either way.
        let multiline = self.wrap.borrow().multiline;
        let text: String =
            text.replace("\r\n", "\n").chars().filter(|c| !c.is_control() || (multiline && *c == '\n')).collect();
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

    /// The same, but `read_only` refuses anything that would change the text.
    ///
    /// Selecting, moving through it, selecting all of it and copying all still
    /// work — that is the whole point of read-only text you can select. What
    /// is turned off is typing, deleting, cutting and pasting.
    fn apply_with(&self, event: &KeyEvent, read_only: bool) -> KeyOutcome {
        let outcome = self.apply_inner(event, read_only);
        // Belt and braces: whatever the branches above decided, read-only text
        // never reports a change, because nothing can have changed.
        if read_only && matches!(outcome, KeyOutcome::Changed | KeyOutcome::Submitted) {
            return KeyOutcome::Ignored;
        }
        outcome
    }

    fn apply_inner(&self, event: &KeyEvent, read_only: bool) -> KeyOutcome {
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
                "x" if !read_only => {
                    if self.cut() {
                        KeyOutcome::Changed
                    } else {
                        KeyOutcome::Ignored
                    }
                }
                "v" if !read_only => {
                    if self.paste() {
                        KeyOutcome::Changed
                    } else {
                        KeyOutcome::Ignored
                    }
                }
                "x" | "v" => KeyOutcome::Ignored,
                _ => {
                    // Ctrl/Cmd with Home or End goes to the ends of the whole
                    // text, whatever line the caret is on.
                    let mut v = self.value.borrow_mut();
                    let len = v.len();
                    match event.key {
                        LogicalKey::Home => v.move_caret(0, event.shift),
                        LogicalKey::End => v.move_caret(len, event.shift),
                        _ => return KeyOutcome::Ignored,
                    }
                    KeyOutcome::Moved
                }
            };
        }

        let wrap = self.wrap.borrow();
        // The column the caret is aiming for only lasts a run of up and down.
        if !matches!(event.key, LogicalKey::ArrowUp | LogicalKey::ArrowDown) {
            wrap.goal_x.set(None);
        }
        let mut v = self.value.borrow_mut();
        // A key press settles whatever an input method was composing.
        v.composing = None;
        let len = v.len();
        v.selection = v.selection.clamped(len);
        let selection = v.selection;
        let shift = event.shift;
        // Read-only text still moves and selects; it just cannot be edited.
        // Everything below this line that would change `v.text` is gated here
        // rather than in each arm, so a key added later is refused by default.
        if read_only
            && matches!(
                event.key,
                LogicalKey::Backspace | LogicalKey::Delete | LogicalKey::Enter | LogicalKey::Tab
            )
        {
            return KeyOutcome::Ignored;
        }
        if read_only {
            if let LogicalKey::Character(_) = event.key {
                return KeyOutcome::Ignored;
            }
        }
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
            LogicalKey::ArrowUp | LogicalKey::ArrowDown => {
                let down = matches!(event.key, LogicalKey::ArrowDown);
                if wrap.starts.len() < 2 {
                    // One line: there is nowhere to go but the ends of it,
                    // which is what a single-line field has always done.
                    v.move_caret(if down { len } else { 0 }, shift);
                    return KeyOutcome::Moved;
                }
                let line = wrap.line_of(selection.extent);
                let target = if down { line + 1 } else { line.wrapping_sub(1) };
                if target >= wrap.starts.len() {
                    // Off the top or the bottom, so to the very start or the
                    // very end — what every other editor does.
                    v.move_caret(if down { len } else { 0 }, shift);
                    wrap.goal_x.set(None);
                    return KeyOutcome::Moved;
                }
                let x = wrap.goal_x.get().unwrap_or_else(|| wrap.x_of(selection.extent));
                v.move_caret(wrap.index_at(target, x), shift);
                wrap.goal_x.set(Some(x));
                KeyOutcome::Moved
            }
            // Home and End are about the line the caret is on; Ctrl with them
            // is about the whole text, and was handled above.
            LogicalKey::Home => {
                let line = wrap.line_of(selection.extent);
                v.move_caret(wrap.starts.get(line).copied().unwrap_or(0), shift);
                KeyOutcome::Moved
            }
            LogicalKey::End => {
                let to = if wrap.starts.is_empty() { len } else { wrap.line_end(wrap.line_of(selection.extent)) };
                v.move_caret(to, shift);
                KeyOutcome::Moved
            }
            LogicalKey::Enter => {
                if !wrap.multiline {
                    return KeyOutcome::Submitted;
                }
                v.replace_selection("\n");
                KeyOutcome::Changed
            }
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
    /// How tall the field is allowed to grow, in lines.
    ///
    /// `Some(1)` is a single-line field: it never wraps, scrolls sideways to
    /// follow the caret, and Enter submits. Anything else is a text area — it
    /// wraps at its own width, Enter puts in a newline, and the up and down
    /// arrows move between lines. `None` grows with the text for as long as
    /// the text goes on; `Some(n)` stops at `n` lines and scrolls inside.
    /// Selectable but not editable: a caret is not drawn, no soft keyboard is
    /// asked for, and typing, deleting, cutting and pasting do nothing.
    /// Dragging, Ctrl/Cmd + A and Ctrl/Cmd + C still work, which is what makes
    /// text on a page something a reader can copy.
    pub read_only: bool,
    pub max_lines: Option<usize>,
    /// How tall the field is before anything is typed, in lines.
    pub min_lines: usize,
}

impl EditableText {
    /// The default Material selection tint.
    pub const DEFAULT_SELECTION_COLOR: Color = Color(0x6633_B5E5);

    /// Whether this field holds more than one line.
    pub fn is_multiline(&self) -> bool {
        self.max_lines != Some(1)
    }
}

impl Default for EditableText {
    fn default() -> Self {
        EditableText {
            controller: TextEditingController::new(),
            style: TextStyle::new(),
            cursor_color: Color(0xFF00_0000),
            hint_text: None,
            hint_style: TextStyle::new(),
            obscure_text: false,
            on_changed: None,
            on_submitted: None,
            focus_id: None,
            selection_color: EditableText::DEFAULT_SELECTION_COLOR,
            read_only: false,
            max_lines: Some(1),
            min_lines: 1,
        }
    }
}

impl RenderObjectWidget for EditableText {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let focus_id = self.focus_id.unwrap_or_else(|| cx.element_id());
        // Said before the first layout, because a key can arrive before one:
        // whether Enter submits is not something to get wrong even once.
        self.controller.wrap.borrow_mut().multiline = self.is_multiline();
        let controller = self.controller.clone();
        let on_changed = self.on_changed.clone();
        let on_submitted = self.on_submitted.clone();
        let read_only = self.read_only;
        let key_handler: crate::framework::KeyHandler =
            Rc::new(move |event: &KeyEvent| match controller.apply_with(event, read_only) {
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
                    // A phone keyboard sends its return key as text. In a
                    // text area that is a new line; anywhere else it is
                    // the end of the entry.
                    if text == "
" && !composing.wrap.borrow().multiline {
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
            read_only: self.read_only,
            hint: self.hint_text.clone(),
            hint_style: self.hint_style,
            handlers,
            composing: self.controller.composing(),
            wrap: self.controller.wrap.clone(),
            max_lines: self.max_lines,
            min_lines: self.min_lines.max(1),
            layout: None,
            scroll: Cell::new(Offset::ZERO),
            size: Size::ZERO,
        })
    }
}

struct RenderEditable {
    /// Selectable but not editable. See [`EditableText::read_only`].
    read_only: bool,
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
    /// Shared with the controller: this is what publishes the line breaks the
    /// caret moves along.
    wrap: Rc<RefCell<Wrap>>,
    max_lines: Option<usize>,
    min_lines: usize,
    layout: Option<TextLayout>,
    /// The scroll from the last layout, so hit testing agrees with what is
    /// actually on screen. A single-line field scrolls sideways to follow the
    /// caret; a text area scrolls down.
    scroll: Cell<Offset>,
    size: Size,
}

impl RenderEditable {
    fn multiline(&self) -> bool {
        self.max_lines != Some(1)
    }

    fn line_height(&self) -> f32 {
        self.layout.as_ref().map(|l| l.line_height).unwrap_or(0.0)
    }

    /// Where character `index` sits in the text, before any scrolling: `dx`
    /// along its line, `dy` at the top of it.
    fn position_of(&self, index: usize) -> Offset {
        let wrap = self.wrap.borrow();
        Offset::new(wrap.x_of(index), wrap.line_of(index) as f32 * self.line_height())
    }

    /// How far the text has to move for the caret to be on screen.
    fn scroll_for_caret(&self) -> Offset {
        let caret = self.position_of(self.selection.extent);
        if !self.multiline() {
            return Offset::new((caret.dx - self.size.width + 2.0).max(0.0), 0.0);
        }
        // Nothing remembers a scroll between frames — a render object is built
        // again on every keystroke — so it is worked out from the caret: far
        // enough for its line to show, and no further than the last line.
        let content = self.layout.as_ref().map(|l| l.lines.len()).unwrap_or(1) as f32 * self.line_height();
        let furthest = (content - self.size.height).max(0.0);
        Offset::new(0.0, (caret.dy + self.line_height() - self.size.height).max(0.0).min(furthest))
    }

    /// The character boundary nearest to a point in this object's coordinates.
    fn index_at(&self, position: Offset) -> usize {
        let scroll = self.scroll.get();
        let wrap = self.wrap.borrow();
        let line = if self.multiline() && self.line_height() > 0.0 {
            let line = ((position.dy + scroll.dy) / self.line_height()).floor().max(0.0) as usize;
            line.min(wrap.starts.len().saturating_sub(1))
        } else {
            0
        };
        wrap.index_at(line, position.dx + scroll.dx)
    }

    /// Publishes where the lines broke, so the keyboard can move along them.
    fn publish(&self, layout: &TextLayout) {
        let mut wrap = self.wrap.borrow_mut();
        wrap.starts = layout.lines.iter().map(|l| l.start).collect();
        wrap.lines = layout.lines.iter().map(|l| l.text.clone()).collect();
        wrap.style = self.style;
        wrap.multiline = self.multiline();
        if wrap.starts.is_empty() {
            wrap.starts.push(0);
            wrap.lines.push(String::new());
        }
    }
}

impl RenderObject for RenderEditable {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let multiline = self.multiline();
        // A single-line field runs on for as long as the text does and scrolls
        // to follow the caret; a text area wraps inside its own width.
        let wrap_at = if multiline && c.has_bounded_width() { c.max_width } else { f32::INFINITY };
        // Never ellipsized: the caret has to be able to reach every character,
        // and "…" is not one of them.
        let layout = TextLayout::with_overflow(&self.text, &self.style, wrap_at, None, TextOverflow::Clip);
        let width = if c.has_bounded_width() { c.max_width } else { layout.size.width + 2.0 };

        let lines = layout.lines.len().max(1);
        let visible = match self.max_lines {
            Some(max) => lines.clamp(self.min_lines.min(max.max(1)), max.max(1)),
            None => lines.max(self.min_lines),
        };
        self.size = c.constrain(Size::new(width, (visible as f32 * layout.line_height).ceil()));
        self.publish(&layout);
        self.layout = Some(layout);
        // Hit testing happens before the first paint, so fix the scroll now.
        self.scroll.set(self.scroll_for_caret());
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let Some(layout) = &self.layout else { return };
        let scroll = self.scroll_for_caret();
        self.scroll.set(scroll);
        let bounds = Rect::from_offset_size(offset, self.size);
        canvas.push_clip(bounds.inflate(1.0));
        let line_height = layout.line_height;
        let selection = self.selection;

        if self.text.is_empty() {
            if let Some(hint) = &self.hint {
                canvas.draw_text_run(
                    hint,
                    offset.dx,
                    offset.dy + layout.baseline,
                    &self.hint_style,
                    self.hint_style.resolved_color(),
                );
            }
        }

        for (index, line) in layout.lines.iter().enumerate() {
            let top = offset.dy + index as f32 * line_height - scroll.dy;
            // Lines scrolled out of the box cost nothing to skip.
            if top + line_height < bounds.top || top > bounds.bottom() {
                continue;
            }
            let left = offset.dx - scroll.dx;
            let x_of = |at: usize| {
                let prefix: String = line.text.chars().take(at.saturating_sub(line.start)).collect();
                left + measure_text(&prefix, &self.style)
            };
            let end = line.start + line.text.chars().count();

            // The highlight goes under the glyphs.
            if self.focused && !selection.is_collapsed() && selection.start() <= end && selection.end() >= line.start {
                let from = x_of(selection.start().max(line.start));
                let to = x_of(selection.end().min(end));
                // A selection that runs on to the next line took in the break
                // as well, shown as a sliver past the last glyph.
                let tail = if selection.end() > end { line_height * 0.3 } else { 0.0 };
                canvas.draw_rect(
                    Rect::from_ltwh(from, top, (to - from + tail).max(1.0), line_height),
                    self.selection_color,
                );
            }

            if !line.text.is_empty() {
                canvas.draw_text_run(
                    &line.text,
                    left,
                    top + layout.baseline,
                    &self.style,
                    self.style.resolved_color(),
                );
            }

            // Text an input method has not settled on yet is underlined, which
            // is how every platform shows that it is still being worked out.
            if let Some(composing) = self.composing {
                let composing = composing.clamped(self.text.chars().count());
                if !composing.is_empty() && composing.start <= end && composing.end >= line.start {
                    let from = x_of(composing.start.max(line.start));
                    let to = x_of(composing.end.min(end));
                    canvas.draw_rect(
                        Rect::from_ltwh(from, top + line_height - 2.0, (to - from).max(1.0), 1.5),
                        self.style.resolved_color(),
                    );
                }
            }
        }

        // A caret is only drawn for a collapsed selection, as elsewhere — and
        // never on read-only text, where it would promise an edit that cannot
        // happen.
        if self.focused && selection.is_collapsed() && !self.read_only {
            let caret = self.position_of(selection.extent);
            canvas.draw_rect(
                Rect::from_ltwh(
                    offset.dx + caret.dx - scroll.dx,
                    offset.dy + caret.dy - scroll.dy + 1.0,
                    2.0,
                    line_height - 2.0,
                ),
                self.cursor_color,
            );
        }
        canvas.pop_clip();
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size.contains(position) {
            return false;
        }
        result.add(self.focus_id, HitTarget::Text(self.index_at(position), self.handlers.clone()));
        result.add(self.focus_id, HitTarget::Focus);
        true
    }
}

/// Text a reader can select and copy, but not change.
///
/// An app that draws its own pixels has no text for the browser or the system
/// to select — there is nothing in a canvas to drag across. So selection is
/// the framework's job, and this is it: drag to select, double-click for a
/// word, Ctrl/Cmd + A for all of it, Ctrl/Cmd + C to copy.
///
/// ```no_run
/// use crust::widgets::*;
///
/// # fn demo() -> Widget {
/// SelectableText::new("A line somebody might want to copy.").into_widget()
/// # }
/// ```
///
/// Use it for anything a reader might reasonably want out of the app: a code
/// sample, an error message, an id, a licence key. Plain [`Text`] stays the
/// right choice for a label or a button, which nobody copies and which should
/// not take focus.
pub struct SelectableText {
    editable: EditableText,
}

impl SelectableText {
    pub fn new(text: impl Into<String>) -> SelectableText {
        SelectableText {
            editable: EditableText {
                controller: TextEditingController::with_text(text),
                read_only: true,
                // Wraps like the text it replaces rather than scrolling as one
                // line, which is what a field does.
                max_lines: None,
                ..Default::default()
            },
        }
    }

    pub fn style(mut self, style: TextStyle) -> SelectableText {
        self.editable.style = style;
        self
    }

    /// The colour the selection is painted in.
    pub fn selection_color(mut self, color: Color) -> SelectableText {
        self.editable.selection_color = color;
        self
    }

    /// Caps the height, as `Text::max_lines` does.
    pub fn max_lines(mut self, lines: usize) -> SelectableText {
        self.editable.max_lines = Some(lines);
        self
    }

    /// The controller, for selecting or copying from code —
    /// `controller.select_all()` then `controller.copy()` is a copy button.
    pub fn controller(mut self, controller: TextEditingController) -> SelectableText {
        let text = self.editable.controller.text();
        if controller.text().is_empty() && !text.is_empty() {
            controller.set_text(text);
        }
        self.editable.controller = controller;
        self
    }
}

impl StatelessWidget for SelectableText {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        EditableText {
            controller: self.editable.controller.clone(),
            style: self.editable.style,
            read_only: true,
            selection_color: self.editable.selection_color,
            max_lines: self.editable.max_lines,
            min_lines: self.editable.min_lines,
            ..Default::default()
        }
        .into_widget()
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
