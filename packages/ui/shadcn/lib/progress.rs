//! `<Progress />` and `<Skeleton />` — the two things shadcn shows while it is
//! waiting for something.

use crust::animation::AnimationController;
use crust::time::Duration;
use crust::widgets::*;

use crate::theme::Theme;

/// `h-2`.
pub const PROGRESS_HEIGHT: f32 = 8.0;

/// One full fade and back, which is what `animate-pulse` runs in.
const PULSE: Duration = Duration::from_millis(1000);

/// A determinate progress bar: `bg-primary/20` behind, `bg-primary` in front.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Progress {
/// Progress::new(0.66)
/// # }
/// ```
pub struct Progress {
    /// Between 0 and 1.
    value: f32,
    height: f32,
}

impl Progress {
    pub fn new(value: f32) -> Self {
        Progress { value: value.clamp(0.0, 1.0), height: PROGRESS_HEIGHT }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
}

impl StatelessWidget for Progress {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let c = theme.colors;
        let radius = self.height / 2.0;
        // The filled part is a share of the track rather than a width, which
        // is the same thing `translate-x-[-N%]` does on the web.
        let filled = (self.value * 1000.0).round() as u32;
        let bar = Row::new(children![
            Flexible::new(ColoredBox::new(c.primary, SizedBox::expand())).flex(filled).fit(FlexFit::Tight),
            Flexible::new(SizedBox::new()).flex(1000 - filled).fit(FlexFit::Tight),
        ]);
        Semantics::new(
            Container::new()
                .height(self.height)
                .decoration(
                    BoxDecoration::new()
                        .color(Color::alpha_blend(c.primary.with_opacity(0.2), c.background))
                        .border_radius(BorderRadius::circular(radius)),
                )
                .child(ClipRRect::new(bar).border_radius(BorderRadius::circular(radius))),
        )
        .properties(SemanticsProperties {
            role: SemanticsRole::ProgressIndicator,
            range: Some((self.value as f64, 0.0, 1.0)),
            enabled: true,
            ..SemanticsProperties::default()
        })
        .into_widget()
    }
}

/// `<Skeleton />`: `bg-accent animate-pulse rounded-md`, a placeholder in the
/// shape of the thing that has not arrived yet.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Skeleton {
/// Skeleton::new().width(240.0).height(16.0)
/// # }
/// ```
///
/// The pulse never stops, so a widget test that has one on screen should use
/// `pump_for` rather than `pump_and_settle`, which waits for a frame with
/// nothing animating and would wait forever.
pub struct Skeleton {
    width: Option<f32>,
    height: f32,
    radius: Option<f32>,
    circle: bool,
}

impl Skeleton {
    pub fn new() -> Self {
        Skeleton { width: None, height: 16.0, radius: None, circle: false }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// `rounded-full`: a placeholder for an avatar.
    pub fn circle(mut self, diameter: f32) -> Self {
        self.circle = true;
        self.width = Some(diameter);
        self.height = diameter;
        self
    }
}

impl Default for Skeleton {
    fn default() -> Self {
        Skeleton::new()
    }
}

/// Keeps the pulse going for as long as the placeholder is on screen.
pub struct SkeletonState {
    controller: AnimationController,
}

impl StatefulWidget for Skeleton {
    type State = SkeletonState;
    fn create_state(&self) -> SkeletonState {
        SkeletonState { controller: AnimationController::new(PULSE) }
    }
}

impl State for SkeletonState {
    type Widget = Skeleton;

    fn init_state(&mut self, _widget: &Skeleton) {
        self.controller.repeat_reverse();
    }

    fn dispose(&mut self) {
        self.controller.dispose();
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let radius = if widget.circle { widget.height / 2.0 } else { widget.radius.unwrap_or(theme.radius.md) };
        let mut block = Container::new()
            .height(widget.height)
            .decoration(BoxDecoration::new().color(theme.colors.accent).border_radius(BorderRadius::circular(radius)));
        if let Some(width) = widget.width {
            block = block.width(width);
        }
        // `animate-pulse`: all the way down to half, and back.
        let opacity = 1.0 - self.controller.value() * 0.5;
        Semantics::hidden(Opacity::new(opacity, block)).into_widget()
    }
}
