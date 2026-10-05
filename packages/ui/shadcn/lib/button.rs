//! `<Button />`.
//!
//! The six variants and four sizes shadcn ships, with the same numbers its
//! Tailwind classes compile to: `h-9 px-4` for the default size, `rounded-md`
//! corners, `text-sm font-medium` labels, and the hover colours written as
//! `bg-primary/90` and `bg-secondary/80`.

use std::rc::Rc;

use crust::widgets::*;

use crate::theme::Theme;

/// Which of shadcn's looks the button wears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    /// A solid button in the primary colour. The one you reach for.
    #[default]
    Default,
    /// Solid red, for something that cannot be undone.
    Destructive,
    /// A border and nothing else, until it is hovered.
    Outline,
    /// A quiet filled button, for the action beside the main one.
    Secondary,
    /// No border and no fill: it appears on hover.
    Ghost,
    /// Text that behaves like a link — underlined when hovered.
    Link,
}

/// `size="sm"`, `"lg"` and `"icon"`, plus the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    /// `h-9 px-4 py-2`.
    #[default]
    Default,
    /// `h-8 px-3`.
    Sm,
    /// `h-10 px-6`.
    Lg,
    /// `size-9`: square, for a button that is only an icon.
    Icon,
}

impl Size {
    /// The `h-*` class, in logical pixels.
    pub fn height(self) -> f32 {
        match self {
            Size::Default => 36.0,
            Size::Sm => 32.0,
            Size::Lg => 40.0,
            Size::Icon => 36.0,
        }
    }

    /// The `px-*` class.
    pub fn padding_x(self) -> f32 {
        match self {
            Size::Default => 16.0,
            Size::Sm => 12.0,
            Size::Lg => 24.0,
            Size::Icon => 0.0,
        }
    }

    /// `gap-2`, except `gap-1.5` on the small size.
    pub fn gap(self) -> f32 {
        match self {
            Size::Sm => 6.0,
            _ => 8.0,
        }
    }
}

/// A shadcn button.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn save() {}
/// # fn demo() -> Button {
/// Button::new("Save changes").on_pressed(save)
/// # }
/// # fn cancel_button() -> Button {
/// Button::new("Cancel").outline()
/// # }
/// ```
///
/// A button with no `on_pressed` is disabled, and is drawn at half opacity the
/// way `disabled:opacity-50` draws it.
#[derive(Clone)]
pub struct Button {
    label: Option<String>,
    child: Option<Widget>,
    leading: Option<Widget>,
    trailing: Option<Widget>,
    variant: Variant,
    size: Size,
    on_pressed: Option<VoidCallback>,
    /// `w-full`: fills the width it is given instead of hugging its label.
    block: bool,
}

impl Button {
    /// A button with a text label.
    pub fn new(label: impl Into<String>) -> Self {
        Button {
            label: Some(label.into()),
            child: None,
            leading: None,
            trailing: None,
            variant: Variant::default(),
            size: Size::default(),
            on_pressed: None,
            block: false,
        }
    }

    /// A button holding a widget rather than a string.
    pub fn with<M>(child: impl IntoWidget<M>) -> Self {
        let mut button = Button::new("");
        button.label = None;
        button.child = Some(child.into_widget());
        button
    }

    /// An icon-only button: square, with no horizontal padding.
    pub fn icon(icon: IconData) -> Self {
        let mut button = Button::with(Icon::new(icon).size(16.0));
        button.size = Size::Icon;
        button
    }

    /// Something before the label, `gap-2` away from it — usually an icon.
    pub fn leading<M>(mut self, widget: impl IntoWidget<M>) -> Self {
        self.leading = Some(widget.into_widget());
        self
    }

    /// Something after the label.
    pub fn trailing<M>(mut self, widget: impl IntoWidget<M>) -> Self {
        self.trailing = Some(widget.into_widget());
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn destructive(self) -> Self {
        self.variant(Variant::Destructive)
    }

    pub fn outline(self) -> Self {
        self.variant(Variant::Outline)
    }

    pub fn secondary(self) -> Self {
        self.variant(Variant::Secondary)
    }

    pub fn ghost(self) -> Self {
        self.variant(Variant::Ghost)
    }

    pub fn link(self) -> Self {
        self.variant(Variant::Link)
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn small(self) -> Self {
        self.size(Size::Sm)
    }

    pub fn large(self) -> Self {
        self.size(Size::Lg)
    }

    /// `w-full`: stretches to the width it is given.
    pub fn block(mut self) -> Self {
        self.block = true;
        self
    }

    pub fn on_pressed(mut self, f: impl Fn() + 'static) -> Self {
        self.on_pressed = Some(Rc::new(f));
        self
    }

    /// Attaches a handler that may not be there — a button with `None` is
    /// disabled, which is how shadcn spells a form that is not ready yet.
    pub fn on_pressed_opt(mut self, f: Option<VoidCallback>) -> Self {
        self.on_pressed = f;
        self
    }

    /// Runs `f` first, then whatever the button was already going to do.
    ///
    /// This is how a [`Dialog`](crate::Dialog) closes itself when one of its
    /// buttons is pressed without taking that button's own handler away. A
    /// button with nothing on it becomes enabled, since closing the dialog is
    /// now something it does.
    pub fn on_pressed_before(mut self, f: impl Fn() + 'static) -> Self {
        let already = self.on_pressed.take();
        self.on_pressed = Some(Rc::new(move || {
            f();
            if let Some(already) = &already {
                already();
            }
        }));
        self
    }
}

/// What one variant looks like in one state.
struct Look {
    background: Color,
    foreground: Color,
    border: Option<Color>,
    underline: bool,
}

impl Button {
    /// The variant's colours, resolved against the theme and the pointer.
    fn look(&self, theme: &Theme, hovered: bool, pressed: bool) -> Look {
        let c = theme.colors;
        // `hover:bg-primary/90` is the fill at 90% over the page behind it;
        // pressing goes one step further, which is what the web gets from
        // `active:` in practice.
        let fade = |color: Color, hover: f32| {
            let opacity = if pressed { hover - 0.1 } else if hovered { hover } else { 1.0 };
            Color::alpha_blend(color.with_opacity(opacity), c.background)
        };
        // For the variants with no fill of their own, hovering paints
        // `bg-accent` behind the label.
        let reveal = || {
            if pressed {
                Color::alpha_blend(theme.hover_overlay(), c.accent)
            } else if hovered {
                c.accent
            } else {
                Colors::TRANSPARENT
            }
        };
        match self.variant {
            Variant::Default => {
                Look { background: fade(c.primary, 0.9), foreground: c.primary_foreground, border: None, underline: false }
            }
            Variant::Destructive => Look {
                background: fade(c.destructive, 0.9),
                foreground: c.destructive_foreground,
                border: None,
                underline: false,
            },
            Variant::Secondary => {
                Look { background: fade(c.secondary, 0.8), foreground: c.secondary_foreground, border: None, underline: false }
            }
            Variant::Outline => Look {
                background: if hovered || pressed { reveal() } else { c.background },
                foreground: if hovered || pressed { c.accent_foreground } else { c.foreground },
                border: Some(c.border),
                underline: false,
            },
            Variant::Ghost => Look {
                background: reveal(),
                foreground: if hovered || pressed { c.accent_foreground } else { c.foreground },
                border: None,
                underline: false,
            },
            Variant::Link => Look {
                background: Colors::TRANSPARENT,
                foreground: c.primary,
                border: None,
                underline: hovered || pressed,
            },
        }
    }
}

#[derive(Default)]
pub struct ButtonState {
    hovered: bool,
    pressed: bool,
}

impl StatefulWidget for Button {
    type State = ButtonState;
    fn create_state(&self) -> ButtonState {
        ButtonState::default()
    }
}

impl State for ButtonState {
    type Widget = Button;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let enabled = widget.on_pressed.is_some();
        let look = widget.look(&theme, enabled && self.hovered, enabled && self.pressed);

        let mut style = theme.font(TextStyle::new())
            .font_size(theme.text.sm)
            .font_weight(FontWeight::W500)
            .color(look.foreground)
            // `leading-none` on a control this short: the label is centred by
            // the box, so the line box should be the glyphs and nothing more.
            .height(1.0);
        if look.underline {
            style = style.decoration(TextDecoration::UNDERLINE);
        }

        // The label and whatever flanks it, `gap-2` apart.
        let gap = widget.size.gap();
        let mut row: Vec<Widget> = Vec::new();
        let push = |w: Widget, row: &mut Vec<Widget>| {
            if !row.is_empty() {
                row.push(SizedBox::new().width(gap).into_widget());
            }
            row.push(w);
        };
        if let Some(leading) = &widget.leading {
            push(leading.clone(), &mut row);
        }
        match (&widget.label, &widget.child) {
            (Some(label), _) if !label.is_empty() => {
                push(Text::new(label.clone()).style(style).into_widget(), &mut row)
            }
            (_, Some(child)) => push(child.clone(), &mut row),
            _ => {}
        }
        if let Some(trailing) = &widget.trailing {
            push(trailing.clone(), &mut row);
        }

        let content = IconTheme::new(
            IconThemeData { size: Some(16.0), color: Some(look.foreground) },
            DefaultTextStyle::new(
                style,
                Row::new(row)
                    .main_axis_size(if widget.block { MainAxisSize::Max } else { MainAxisSize::Min })
                    .main_axis_alignment(MainAxisAlignment::Center)
                    .cross_axis_alignment(CrossAxisAlignment::Center),
            ),
        );

        let mut decoration =
            BoxDecoration::new().color(look.background).border_radius(BorderRadius::circular(theme.radius.md));
        if let Some(border) = look.border {
            decoration = decoration.border(Border::all(border, 1.0));
        }

        // No `alignment` here: a Container with one fills the width it is
        // offered, and an inline-flex button is as wide as its label plus
        // `px-*`. The row inside does the centring instead.
        let mut surface = Container::new().height(widget.size.height()).decoration(decoration).child(content);
        if widget.size == Size::Icon {
            surface = surface.width(widget.size.height()).alignment(Alignment::CENTER);
        } else {
            surface = surface.padding(EdgeInsets::symmetric(0.0, widget.size.padding_x()));
        }

        // `disabled:opacity-50`, and with it `disabled:pointer-events-none`.
        let faded: Widget =
            if enabled { surface.into_widget() } else { Opacity::new(0.5, surface).into_widget() };

        let mut gesture = GestureDetector::new(faded).behavior(HitTestBehavior::Opaque);
        if let Some(on_pressed) = widget.on_pressed.clone() {
            gesture = gesture
                .on_tap_down(context.set_state(|s| s.pressed = true))
                .on_tap_up(context.set_state(|s| s.pressed = false))
                .on_tap_cancel(context.set_state(|s| s.pressed = false))
                .on_tap(move || on_pressed());
        }

        let described = Semantics::new(gesture)
            .button(widget.on_pressed.clone())
            .label(widget.label.clone().unwrap_or_default())
            .merge();

        MouseRegion::new(described)
            .cursor(if enabled { MouseCursor::Click } else { MouseCursor::Defer })
            .on_enter(context.set_state(|s| s.hovered = true))
            .on_exit(context.set_state(|s| {
                s.hovered = false;
                s.pressed = false;
            }))
            .into_widget()
    }
}
