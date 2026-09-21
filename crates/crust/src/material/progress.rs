//! Progress indicators: spinners and progress bars.

use std::f32::consts::PI;
use std::time::Duration;

use crate::animation::AnimationController;
use crate::canvas::{Canvas, Path};
use crate::color::Color;
use crate::framework::{
    BuildContext, IntoWidget, RenderObjectWidget, State, StateContext, StatefulWidget, Widget,
};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::material::theme::Theme;
use crate::render::{HitTestResult, RenderObject};

/// Time for one full turn of an indeterminate indicator.
const SPIN: Duration = Duration::from_millis(1400);

/// A Material circular progress indicator. Without a `value` it spins
/// (indeterminate); with one it shows that fraction, from 0.0 to 1.0.
pub struct CircularProgressIndicator {
    value: Option<f32>,
    color: Option<Color>,
    background_color: Option<Color>,
    stroke_width: f32,
    /// Diameter; Flutter sizes the indicator from its constraints, Crust
    /// defaults to 36 logical pixels like Material.
    size: f32,
}

impl Default for CircularProgressIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl CircularProgressIndicator {
    pub fn new() -> Self {
        CircularProgressIndicator { value: None, color: None, background_color: None, stroke_width: 4.0, size: 36.0 }
    }

    /// 0.0..=1.0 for a determinate indicator.
    pub fn value(mut self, value: f32) -> Self {
        self.value = Some(value);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width;
        self
    }

    /// The diameter in logical pixels (36 by default).
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

/// Keeps the spin going while an indeterminate indicator is on screen.
pub struct SpinState {
    controller: AnimationController,
}

impl StatefulWidget for CircularProgressIndicator {
    type State = SpinState;
    fn create_state(&self) -> SpinState {
        SpinState { controller: AnimationController::new(SPIN) }
    }
}

impl State for SpinState {
    type Widget = CircularProgressIndicator;

    fn init_state(&mut self, widget: &CircularProgressIndicator) {
        if widget.value.is_none() {
            self.controller.repeat();
        }
    }

    fn dispose(&mut self) {
        self.controller.dispose();
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let cs = Theme::of(context).color_scheme;
        let color = widget.color.unwrap_or(cs.primary);
        let background = widget.background_color;
        let stroke = widget.stroke_width;
        let value = widget.value;
        // An indeterminate indicator keeps animating; a determinate one doesn't.
        if value.is_some() && self.controller.is_animating() {
            self.controller.stop();
        } else if value.is_none() && !self.controller.is_animating() {
            self.controller.repeat();
        }
        let t = self.controller.value();
        CircularPainter { size: widget.size, value, t, color, background, stroke }.into_widget()
    }
}

struct CircularPainter {
    size: f32,
    value: Option<f32>,
    t: f32,
    color: Color,
    background: Option<Color>,
    stroke: f32,
}

impl RenderObjectWidget for CircularPainter {
    fn create_render_object(&self, _cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderCircular {
            preferred: self.size,
            value: self.value,
            t: self.t,
            color: self.color,
            background: self.background,
            stroke: self.stroke,
            size: Size::ZERO,
        })
    }
}

struct RenderCircular {
    preferred: f32,
    value: Option<f32>,
    t: f32,
    color: Color,
    background: Option<Color>,
    stroke: f32,
    size: Size,
}

impl RenderObject for RenderCircular {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.size = c.constrain(Size::square(self.preferred));
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let rect = Rect::from_offset_size(offset, self.size);
        let radius = (rect.width.min(rect.height) - self.stroke) / 2.0;
        if radius <= 0.0 {
            return;
        }
        let center = rect.center();
        if let Some(bg) = self.background {
            canvas.stroke_circle(center, radius, bg, self.stroke);
        }
        let (start, sweep) = match self.value {
            // Determinate: clockwise from twelve o'clock.
            Some(v) => (-PI / 2.0, v.clamp(0.0, 1.0) * 2.0 * PI),
            // Indeterminate: a growing and shrinking arc that also rotates.
            None => {
                let t = self.t;
                let sweep = 2.0 * PI * (0.05 + 0.75 * (PI * t).sin().abs());
                (2.0 * PI * (1.5 * t) - PI / 2.0, sweep)
            }
        };
        if sweep <= 0.0 {
            return;
        }
        let mut path = Path::new();
        path.add_arc(center, radius, start, sweep);
        canvas.stroke_path(&path, self.color, self.stroke);
    }

    fn hit_test(&self, position: Offset, _result: &mut HitTestResult) -> bool {
        self.size.contains(position)
    }
}

// ---------------------------------------------------------------------------
// LinearProgressIndicator
// ---------------------------------------------------------------------------

/// A Material progress bar; indeterminate unless `value` is set.
pub struct LinearProgressIndicator {
    value: Option<f32>,
    color: Option<Color>,
    background_color: Option<Color>,
    min_height: f32,
}

impl Default for LinearProgressIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl LinearProgressIndicator {
    pub fn new() -> Self {
        LinearProgressIndicator { value: None, color: None, background_color: None, min_height: 4.0 }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = Some(value);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = height;
        self
    }
}

impl StatefulWidget for LinearProgressIndicator {
    type State = LinearState;
    fn create_state(&self) -> LinearState {
        LinearState { controller: AnimationController::new(Duration::from_millis(1800)) }
    }
}

pub struct LinearState {
    controller: AnimationController,
}

impl State for LinearState {
    type Widget = LinearProgressIndicator;

    fn init_state(&mut self, widget: &LinearProgressIndicator) {
        if widget.value.is_none() {
            self.controller.repeat();
        }
    }

    fn dispose(&mut self) {
        self.controller.dispose();
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let cs = Theme::of(context).color_scheme;
        if widget.value.is_some() && self.controller.is_animating() {
            self.controller.stop();
        } else if widget.value.is_none() && !self.controller.is_animating() {
            self.controller.repeat();
        }
        LinearPainter {
            value: widget.value,
            t: self.controller.value(),
            color: widget.color.unwrap_or(cs.primary),
            background: widget.background_color.unwrap_or(cs.surface_container_highest),
            min_height: widget.min_height,
        }
        .into_widget()
    }
}

struct LinearPainter {
    value: Option<f32>,
    t: f32,
    color: Color,
    background: Color,
    min_height: f32,
}

impl RenderObjectWidget for LinearPainter {
    fn create_render_object(&self, _cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderLinear {
            value: self.value,
            t: self.t,
            color: self.color,
            background: self.background,
            min_height: self.min_height,
            size: Size::ZERO,
        })
    }
}

struct RenderLinear {
    value: Option<f32>,
    t: f32,
    color: Color,
    background: Color,
    min_height: f32,
    size: Size,
}

impl RenderObject for RenderLinear {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let width = if c.max_width.is_finite() { c.max_width } else { 200.0 };
        self.size = c.constrain(Size::new(width, self.min_height));
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let rect = Rect::from_offset_size(offset, self.size);
        let radius = rect.height / 2.0;
        canvas.draw_rrect(rect, radius, self.background);
        let bar = match self.value {
            Some(v) => Some((0.0, rect.width * v.clamp(0.0, 1.0))),
            None => {
                // A segment that slides across and then leaves on the right.
                let t = self.t;
                let head = (t * 2.0).clamp(0.0, 1.0);
                let tail = ((t - 0.35) * 2.2).clamp(0.0, 1.0);
                let ease = |x: f32| 1.0 - (1.0 - x).powi(3);
                let (start, end) = (ease(tail) * rect.width, ease(head) * rect.width);
                (end > start).then_some((start, end - start))
            }
        };
        if let Some((x, width)) = bar {
            if width > 0.0 {
                canvas.draw_rrect(Rect::from_ltwh(rect.left + x, rect.top, width, rect.height), radius, self.color);
            }
        }
    }

    fn hit_test(&self, position: Offset, _result: &mut HitTestResult) -> bool {
        self.size.contains(position)
    }
}
