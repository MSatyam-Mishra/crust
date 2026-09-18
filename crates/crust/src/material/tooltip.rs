//! Tooltip: a text label shown while the mouse hovers its child.

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{BuildContext, IntoWidget, RenderObjectWidget, State, StateContext, StatefulWidget, Widget};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::render::{HitTestResult, RenderObject};
use crate::text::{TextLayout, TextStyle};
use crate::widgets::MouseRegion;

pub struct Tooltip {
    message: String,
    child: Widget,
}

impl Tooltip {
    pub fn new<M>(message: impl Into<String>, child: impl IntoWidget<M>) -> Self {
        Tooltip { message: message.into(), child: child.into_widget() }
    }
}

#[derive(Default)]
pub struct TooltipState {
    visible: bool,
}

impl StatefulWidget for Tooltip {
    type State = TooltipState;
    fn create_state(&self) -> TooltipState {
        TooltipState::default()
    }
}

impl State for TooltipState {
    type Widget = Tooltip;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        MouseRegion::new(TooltipBox { message: widget.message.clone(), visible: self.visible, child: widget.child.clone() })
            .on_enter(context.set_state(|s| s.visible = true))
            .on_exit(context.set_state(|s| s.visible = false))
            .into_widget()
    }
}

struct TooltipBox {
    message: String,
    visible: bool,
    child: Widget,
}

impl RenderObjectWidget for TooltipBox {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderTooltip {
            message: self.message.clone(),
            visible: self.visible,
            child: cx.build_child(0, &self.child),
        })
    }
}

struct RenderTooltip {
    message: String,
    visible: bool,
    child: Box<dyn RenderObject>,
}

impl RenderObject for RenderTooltip {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.child.layout(c)
    }
    fn size(&self) -> Size {
        self.child.size()
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        self.child.paint(canvas, offset);
        if !self.visible || self.message.is_empty() {
            return;
        }
        // Painted below the child, like Flutter's default tooltip placement.
        let style = TextStyle::new().font_size(12.0).color(Color(0xFFFF_FFFF));
        let layout = TextLayout::new(&self.message, &style, 240.0, None);
        let size = self.child.size();
        let bubble = Size::new(layout.size.width + 16.0, layout.size.height + 8.0);
        let mut left = offset.dx + (size.width - bubble.width) / 2.0;
        left = left.max(4.0);
        let mut top = offset.dy + size.height + 6.0;
        if top + bubble.height > canvas_height(canvas) {
            top = offset.dy - bubble.height - 6.0;
        }
        let rect = Rect::from_ltwh(left, top, bubble.width, bubble.height);
        canvas.draw_rrect(rect, 4.0, Color(0xE661_6161));
        canvas.draw_text(&layout, Offset::new(left + 8.0, top + 4.0), crate::text::TextAlign::Start, layout.size.width);
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        self.child.hit_test(position, result)
    }
}

fn canvas_height(canvas: &Canvas) -> f32 {
    canvas.physical_size().1 as f32 / canvas.scale()
}
