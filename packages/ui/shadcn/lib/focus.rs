//! The two pieces every focusable shadcn control needs.
//!
//! `focus-visible:ring-[3px] ring-ring/50` is an outline in CSS, which sits
//! outside the box without taking any room in the layout. [`Ring`] does the
//! same here: the halo is a positioned child of a stack that is sized by the
//! control, so turning it on never moves anything.
//!
//! [`FocusRegion`] is the other half. Clicking the padding of a text field
//! should focus it, not miss it, so the whole box claims focus for the element
//! that owns it.

use crust::canvas::Canvas;
use crust::geometry::{BoxConstraints, Offset, Size};
use crust::render::{HitTarget, HitTestResult, RenderObject};
use crust::widgets::*;

/// The `ring-[3px]` halo, drawn outside the control it wraps.
pub(crate) struct Ring {
    visible: bool,
    color: Color,
    /// The control's own corner radius; the ring's is this plus its width.
    radius: f32,
    child: Widget,
}

/// `ring-[3px]`.
pub(crate) const RING_WIDTH: f32 = 3.0;

impl Ring {
    pub(crate) fn new<M>(visible: bool, color: Color, radius: f32, child: impl IntoWidget<M>) -> Self {
        Ring { visible, color, radius, child: child.into_widget() }
    }
}

impl StatelessWidget for Ring {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        if !self.visible {
            return self.child.clone();
        }
        let halo = DecoratedBox::new(
            BoxDecoration::new().color(self.color).border_radius(BorderRadius::circular(self.radius + RING_WIDTH)),
            SizedBox::new(),
        );
        Stack::new(children![
            Positioned::new(halo)
                .left(-RING_WIDTH)
                .top(-RING_WIDTH)
                .right(-RING_WIDTH)
                .bottom(-RING_WIDTH),
            self.child.clone(),
        ])
        .into_widget()
    }
}

/// Makes its whole area focus `focus_id` when clicked, unless something inside
/// it — the editable text itself — already asked for focus.
pub(crate) struct FocusRegion {
    pub(crate) focus_id: ElementId,
    pub(crate) child: Widget,
}

impl RenderObjectWidget for FocusRegion {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderFocusRegion { id: self.focus_id, child: cx.build_child(0, &self.child) })
    }
}

struct RenderFocusRegion {
    id: ElementId,
    child: Box<dyn RenderObject>,
}

impl RenderObject for RenderFocusRegion {
    fn layout(&mut self, constraints: BoxConstraints) -> Size {
        self.child.layout(constraints)
    }

    fn size(&self) -> Size {
        self.child.size()
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        self.child.paint(canvas, offset);
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size().contains(position) {
            return false;
        }
        let before = result.entries.len();
        self.child.hit_test(position, result);
        if !result.entries[before..].iter().any(|e| matches!(e.target, HitTarget::Focus)) {
            result.add(self.id, HitTarget::Focus);
        }
        true
    }
}
