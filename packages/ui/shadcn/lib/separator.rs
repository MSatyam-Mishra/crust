//! `<Separator />`: `bg-border shrink-0`, one pixel thick.

use crust::widgets::*;

use crate::theme::Theme;

/// A hairline between sections.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Separator {
/// Separator::new()
/// # }
/// # fn vertical() -> Separator {
/// Separator::new().vertical()
/// # }
/// ```
///
/// A vertical separator has no length of its own, so it needs a parent that
/// gives it one — a `Row` with `CrossAxisAlignment::Stretch`, or a `SizedBox`.
pub struct Separator {
    axis: Axis,
    /// `my-4` and friends: room around the line.
    spacing: f32,
}

impl Separator {
    pub fn new() -> Self {
        Separator { axis: Axis::Horizontal, spacing: 0.0 }
    }

    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }

    pub fn horizontal(mut self) -> Self {
        self.axis = Axis::Horizontal;
        self
    }

    /// Space on both sides of the line.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
}

impl Default for Separator {
    fn default() -> Self {
        Separator::new()
    }
}

impl StatelessWidget for Separator {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let color = Theme::of(context).colors.border;
        // A pixel one way, and everything it is offered the other. Without the
        // infinity a separator in a `CrossAxisAlignment::Start` column is a
        // pixel wide as well as a pixel tall, which is to say invisible.
        let line = match self.axis {
            Axis::Horizontal => SizedBox::new().height(1.0).width(f32::INFINITY),
            Axis::Vertical => SizedBox::new().width(1.0).height(f32::INFINITY),
        };
        let padding = match self.axis {
            Axis::Horizontal => EdgeInsets::symmetric(self.spacing, 0.0),
            Axis::Vertical => EdgeInsets::symmetric(0.0, self.spacing),
        };
        Semantics::hidden(Padding::new(padding, ColoredBox::new(color, line))).into_widget()
    }
}
