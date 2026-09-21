//! The render tree: layout, painting and hit testing.

use std::rc::Rc;

use crate::canvas::Canvas;
use crate::framework::{ElementId, VoidCallback};
use crate::geometry::{Axis, BoxConstraints, Offset, Size};
use crate::input::MouseCursor;

/// A node in the render tree. Uses Flutter's box protocol: constraints go down,
/// sizes come up, the parent positions the child.
pub trait RenderObject {
    /// Lays out this object (and its children) and returns its size.
    fn layout(&mut self, constraints: BoxConstraints) -> Size;
    /// The size computed by the last [`RenderObject::layout`].
    fn size(&self) -> Size;
    /// Paints this object with its top-left corner at `offset`.
    fn paint(&self, canvas: &mut Canvas, offset: Offset);
    /// Tests whether `position` (local coordinates) hits this object; hit
    /// targets are appended to `result`, deepest first.
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool;
    /// Data read by the parent's layout algorithm (e.g. `Expanded`, `Positioned`).
    fn parent_data(&self) -> ParentData {
        ParentData::None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexFit {
    #[default]
    Tight,
    Loose,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PositionedData {
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ParentData {
    #[default]
    None,
    Flex { flex: u32, fit: FlexFit },
    Positioned(PositionedData),
}

#[derive(Default)]
pub struct TapHandlers {
    pub on_tap: Option<VoidCallback>,
    pub on_tap_down: Option<VoidCallback>,
    pub on_tap_up: Option<VoidCallback>,
    pub on_tap_cancel: Option<VoidCallback>,
}

#[derive(Default)]
pub struct MouseHandlers {
    pub on_enter: Option<VoidCallback>,
    pub on_exit: Option<VoidCallback>,
    pub cursor: MouseCursor,
}

/// Pointer-driven text selection, implemented by editable and selectable text.
pub struct TextSelectionHandlers {
    /// A press landed on the character at `index`. `clicks` is 1 for a single
    /// press, 2 for a double press (select the word), 3 for a triple (select all).
    pub on_select_start: Rc<dyn Fn(usize, u32)>,
    /// The pointer moved over the character at `index` while still pressed.
    pub on_select_extend: Rc<dyn Fn(usize)>,
}

#[derive(Clone)]
pub enum HitTarget {
    Tap(Rc<TapHandlers>),
    Mouse(Rc<MouseHandlers>),
    /// A scrollable along an axis; receives scroll deltas in logical pixels.
    Scroll(Axis, Rc<dyn Fn(f32)>),
    /// A widget that takes keyboard focus when clicked.
    Focus,
    /// Selectable text. The index is the character the pointer is over, worked
    /// out by the render object while it was hit-tested.
    Text(usize, Rc<TextSelectionHandlers>),
}

pub struct HitTestEntry {
    pub id: ElementId,
    pub target: HitTarget,
}

#[derive(Default)]
pub struct HitTestResult {
    pub entries: Vec<HitTestEntry>,
}

impl HitTestResult {
    pub fn add(&mut self, id: ElementId, target: HitTarget) {
        self.entries.push(HitTestEntry { id, target });
    }
}

/// Hit tests an optional child placed at `child_offset`.
pub fn hit_test_child(
    child: &Option<Box<dyn RenderObject>>,
    position: Offset,
    child_offset: Offset,
    result: &mut HitTestResult,
) -> bool {
    match child {
        Some(c) => c.hit_test(position - child_offset, result),
        None => false,
    }
}
