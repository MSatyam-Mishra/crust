//! `<Checkbox />` and `<Switch />`.
//!
//! The checkbox is `size-4 rounded-[4px] border shadow-xs`, filled with the
//! primary colour once it is checked. The switch is `h-[1.15rem] w-8
//! rounded-full` with a `size-4` thumb that slides between the ends.

use std::rc::Rc;

use crust::time::Duration;
use crust::widgets::*;

use crate::focus::Ring;
use crate::theme::Theme;

/// `size-4`.
pub const CHECKBOX_SIZE: f32 = 16.0;
/// `w-8` and `h-[1.15rem]`.
pub const SWITCH_WIDTH: f32 = 32.0;
pub const SWITCH_HEIGHT: f32 = 18.0;
/// `size-4` on the thumb, with a pixel of track showing around it.
pub const SWITCH_THUMB: f32 = 14.0;

/// A shadcn checkbox, optionally with a label beside it.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo(accepted: bool) -> Checkbox {
/// Checkbox::new(accepted).label("Accept the terms").on_changed(|_now| ())
/// # }
/// ```
pub struct Checkbox {
    checked: bool,
    label: Option<String>,
    enabled: bool,
    on_changed: Option<ValueChanged<bool>>,
}

impl Checkbox {
    pub fn new(checked: bool) -> Self {
        Checkbox { checked, label: None, enabled: true, on_changed: None }
    }

    /// A `<Label />` to the right of the box, `gap-2` away, which also toggles
    /// the box when clicked.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Called with what the box would become, not with what it is now.
    pub fn on_changed(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

#[derive(Default)]
pub struct CheckboxState {
    hovered: bool,
}

impl StatefulWidget for Checkbox {
    type State = CheckboxState;
    fn create_state(&self) -> CheckboxState {
        CheckboxState::default()
    }
}

impl State for CheckboxState {
    type Widget = Checkbox;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let c = theme.colors;
        let enabled = widget.enabled && widget.on_changed.is_some();

        // Checked: `bg-primary border-primary text-primary-foreground`.
        let (fill, border) = if widget.checked {
            (c.primary, c.primary)
        } else if self.hovered && enabled {
            (Color::alpha_blend(theme.hover_overlay(), c.background), c.ring)
        } else {
            (c.background, c.input)
        };

        let box_ = Container::new()
            .width(CHECKBOX_SIZE)
            .height(CHECKBOX_SIZE)
            .alignment(Alignment::CENTER)
            .decoration(
                BoxDecoration::new()
                    .color(fill)
                    .border(Border::all(border, 1.0))
                    // `rounded-[4px]` — the checkbox keeps its own, tighter radius.
                    .border_radius(BorderRadius::circular(4.0)),
            )
            .child(if widget.checked {
                Icon::new(Icons::CHECK).size(12.0).color(c.primary_foreground).into_widget()
            } else {
                SizedBox::new().into_widget()
            });

        let ringed = Ring::new(self.hovered && enabled, theme.ring(), 4.0, box_);

        let content: Widget = match &widget.label {
            Some(label) => Row::new(children![
                ringed,
                SizedBox::new().width(8.0),
                crate::input::Label::new(label.clone()).enabled(enabled),
            ])
            .main_axis_size(MainAxisSize::Min)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .into_widget(),
            None => ringed.into_widget(),
        };

        let faded: Widget = if enabled { content } else { Opacity::new(0.5, content).into_widget() };
        toggleable(
            context,
            faded,
            widget.on_changed.clone().filter(|_| widget.enabled).map(|f| {
                let next = !widget.checked;
                Rc::new(move || f(next)) as VoidCallback
            }),
            SemanticsProperties {
                role: SemanticsRole::CheckBox,
                label: widget.label.clone(),
                checked: Some(widget.checked),
                enabled,
                ..SemanticsProperties::default()
            },
            context.set_state(|s| s.hovered = true),
            context.set_state(|s| s.hovered = false),
        )
    }
}

/// A shadcn switch.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo(on: bool) -> Switch {
/// Switch::new(on).label("Airplane mode").on_changed(|_now| ())
/// # }
/// ```
pub struct Switch {
    value: bool,
    label: Option<String>,
    enabled: bool,
    on_changed: Option<ValueChanged<bool>>,
}

impl Switch {
    pub fn new(value: bool) -> Self {
        Switch { value, label: None, enabled: true, on_changed: None }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn on_changed(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

#[derive(Default)]
pub struct SwitchState {
    hovered: bool,
}

impl StatefulWidget for Switch {
    type State = SwitchState;
    fn create_state(&self) -> SwitchState {
        SwitchState::default()
    }
}

impl State for SwitchState {
    type Widget = Switch;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let c = theme.colors;
        let enabled = widget.enabled && widget.on_changed.is_some();
        // `data-[state=checked]:bg-primary data-[state=unchecked]:bg-input`.
        let track = if widget.value { c.primary } else { c.input };
        let thumb = if widget.value { c.primary_foreground } else { c.background };

        let inset = (SWITCH_HEIGHT - SWITCH_THUMB) / 2.0;
        let knob = Container::new()
            .width(SWITCH_THUMB)
            .height(SWITCH_THUMB)
            .decoration(BoxDecoration::new().color(thumb).border_radius(BorderRadius::circular(SWITCH_THUMB / 2.0)));

        let track = Container::new()
            .width(SWITCH_WIDTH)
            .height(SWITCH_HEIGHT)
            .padding(EdgeInsets::all(inset))
            .decoration(
                BoxDecoration::new().color(track).border_radius(BorderRadius::circular(SWITCH_HEIGHT / 2.0)),
            )
            // The thumb slides rather than jumping, which is what
            // `transition-transform` gives it on the web.
            .child(
                AnimatedAlign::new(
                    if widget.value { Alignment::CENTER_RIGHT } else { Alignment::CENTER_LEFT },
                    knob,
                )
                .duration(Duration::from_millis(150))
                .curve(Curves::EASE_OUT),
            );

        let ringed = Ring::new(self.hovered && enabled, theme.ring(), SWITCH_HEIGHT / 2.0, track);

        let content: Widget = match &widget.label {
            Some(label) => Row::new(children![
                ringed,
                SizedBox::new().width(8.0),
                crate::input::Label::new(label.clone()).enabled(enabled),
            ])
            .main_axis_size(MainAxisSize::Min)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .into_widget(),
            None => ringed.into_widget(),
        };

        let faded: Widget = if enabled { content } else { Opacity::new(0.5, content).into_widget() };
        toggleable(
            context,
            faded,
            widget.on_changed.clone().filter(|_| widget.enabled).map(|f| {
                let next = !widget.value;
                Rc::new(move || f(next)) as VoidCallback
            }),
            SemanticsProperties {
                role: SemanticsRole::Switch,
                label: widget.label.clone(),
                checked: Some(widget.value),
                enabled,
                ..SemanticsProperties::default()
            },
            context.set_state(|s| s.hovered = true),
            context.set_state(|s| s.hovered = false),
        )
    }
}

/// The wiring both controls share: a tap that flips them, a pointer that
/// lights them, and a description for a screen reader.
fn toggleable<S: State>(
    _context: &mut StateContext<'_, S>,
    child: Widget,
    on_tap: Option<VoidCallback>,
    mut properties: SemanticsProperties,
    on_enter: impl Fn() + 'static,
    on_exit: impl Fn() + 'static,
) -> Widget {
    let enabled = on_tap.is_some();
    let mut gesture = GestureDetector::new(child).behavior(HitTestBehavior::Opaque);
    if let Some(tap) = on_tap.clone() {
        gesture = gesture.on_tap(move || tap());
    }
    properties.on_tap = on_tap;
    properties.merge_children = true;
    let described = Semantics::new(gesture).properties(properties).into_widget();
    MouseRegion::new(described)
        .cursor(if enabled { MouseCursor::Click } else { MouseCursor::Defer })
        .on_enter(on_enter)
        .on_exit(on_exit)
        .into_widget()
}
