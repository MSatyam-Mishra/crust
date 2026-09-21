//! Material surfaces, ink and buttons.

use std::rc::Rc;

use crate::color::{Color, Colors};
use crate::decoration::{Border, BorderSide, BoxDecoration, BoxShadow, BoxShape};
use crate::framework::{
    BuildContext, IntoWidget, State, StateContext, StatefulWidget, StatelessWidget, VoidCallback, Widget,
};
use crate::geometry::{Alignment, BorderRadius, BoxConstraints, EdgeInsets, Size};
use crate::input::MouseCursor;
use crate::material::theme::Theme;
use crate::text::TextStyle;
use crate::widgets::{
    Align, ConstrainedBox, DecoratedBox, DecorationPosition, DefaultTextStyle, GestureDetector, HitTestBehavior,
    IconTheme, IconThemeData, MouseRegion, Padding,
};

// ---------------------------------------------------------------------------
// Material
// ---------------------------------------------------------------------------

/// A piece of Material: a colored surface with optional elevation, radius and border.
pub struct Material {
    color: Color,
    border_radius: f32,
    elevation: f32,
    border: Option<BorderSide>,
    circle: bool,
    child: Widget,
}

impl Material {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        Material { color: Colors::TRANSPARENT, border_radius: 0.0, elevation: 0.0, border: None, circle: false, child: child.into_widget() }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn border_radius(mut self, radius: BorderRadius) -> Self {
        self.border_radius = radius.radius;
        self
    }

    pub fn elevation(mut self, elevation: f32) -> Self {
        self.elevation = elevation;
        self
    }

    pub fn border(mut self, side: BorderSide) -> Self {
        self.border = Some(side);
        self
    }

    pub fn circle(mut self) -> Self {
        self.circle = true;
        self
    }
}

impl StatelessWidget for Material {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let mut deco = BoxDecoration::new().color(self.color).border_radius(BorderRadius::circular(self.border_radius));
        if self.circle {
            deco = deco.shape(BoxShape::Circle);
        }
        if let Some(side) = self.border {
            deco = deco.border(Border { side });
        }
        if self.elevation > 0.0 {
            deco = deco.box_shadow(vec![BoxShadow::new(theme.color_scheme.shadow, self.elevation)]);
        }
        DecoratedBox::new(deco, self.child.clone()).into_widget()
    }
}

// ---------------------------------------------------------------------------
// InkWell
// ---------------------------------------------------------------------------

/// A rectangular area that responds to hover and press with an overlay.
pub struct InkWell {
    child: Widget,
    on_tap: Option<VoidCallback>,
    border_radius: f32,
    overlay_color: Option<Color>,
    circle: bool,
}

impl InkWell {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        InkWell { child: child.into_widget(), on_tap: None, border_radius: 0.0, overlay_color: None, circle: false }
    }

    pub fn on_tap(mut self, f: impl Fn() + 'static) -> Self {
        self.on_tap = Some(Rc::new(f));
        self
    }

    pub(crate) fn on_tap_opt(mut self, f: Option<VoidCallback>) -> Self {
        self.on_tap = f;
        self
    }

    pub fn border_radius(mut self, radius: BorderRadius) -> Self {
        self.border_radius = radius.radius;
        self
    }

    pub fn overlay_color(mut self, color: Color) -> Self {
        self.overlay_color = Some(color);
        self
    }

    pub fn circle(mut self) -> Self {
        self.circle = true;
        self
    }
}

#[derive(Default)]
pub struct InkWellState {
    hovered: bool,
    pressed: bool,
}

impl StatefulWidget for InkWell {
    type State = InkWellState;
    fn create_state(&self) -> InkWellState {
        InkWellState::default()
    }
}

impl State for InkWellState {
    type Widget = InkWell;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let enabled = widget.on_tap.is_some();
        let base = widget.overlay_color.unwrap_or(Theme::of(context).color_scheme.on_surface);
        let overlay = match (enabled, self.pressed, self.hovered) {
            (false, _, _) => Colors::TRANSPARENT,
            (true, true, _) => base.with_opacity(0.12),
            (true, false, true) => base.with_opacity(0.08),
            _ => Colors::TRANSPARENT,
        };
        let mut deco = BoxDecoration::new().color(overlay).border_radius(BorderRadius::circular(widget.border_radius));
        if widget.circle {
            deco = deco.shape(BoxShape::Circle);
        }
        let ink = DecoratedBox::new(deco, widget.child.clone()).position(DecorationPosition::Foreground);

        let mut gesture = GestureDetector::new(ink).behavior(HitTestBehavior::Opaque);
        if enabled {
            gesture = gesture
                .on_tap_down(context.set_state(|s| s.pressed = true))
                .on_tap_up(context.set_state(|s| s.pressed = false))
                .on_tap_cancel(context.set_state(|s| s.pressed = false))
                .on_tap_opt(widget.on_tap.clone());
        }
        MouseRegion::new(gesture)
            .cursor(if enabled { MouseCursor::Click } else { MouseCursor::Defer })
            .on_enter(context.set_state(|s| s.hovered = true))
            .on_exit(context.set_state(|s| {
                s.hovered = false;
                s.pressed = false;
            }))
            .into_widget()
    }
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// Overrides for a button's default look (`ElevatedButton.styleFrom(...)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ButtonStyle {
    pub background_color: Option<Color>,
    pub foreground_color: Option<Color>,
    pub padding: Option<EdgeInsets>,
    pub elevation: Option<f32>,
    pub minimum_size: Option<Size>,
    pub border_radius: Option<f32>,
}

impl ButtonStyle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn background_color(mut self, c: Color) -> Self {
        self.background_color = Some(c);
        self
    }

    pub fn foreground_color(mut self, c: Color) -> Self {
        self.foreground_color = Some(c);
        self
    }

    pub fn padding(mut self, p: EdgeInsets) -> Self {
        self.padding = Some(p);
        self
    }

    pub fn elevation(mut self, e: f32) -> Self {
        self.elevation = Some(e);
        self
    }

    pub fn minimum_size(mut self, s: Size) -> Self {
        self.minimum_size = Some(s);
        self
    }

    pub fn border_radius(mut self, r: f32) -> Self {
        self.border_radius = Some(r);
        self
    }
}

pub(crate) struct ButtonSpec {
    pub background: Color,
    pub foreground: Color,
    pub border: Option<BorderSide>,
    pub radius: f32,
    pub padding: EdgeInsets,
    pub min_size: Size,
    pub elevation: f32,
    pub icon_size: f32,
    pub text_style: TextStyle,
    pub circle: bool,
}

impl ButtonSpec {
    fn apply(mut self, style: &ButtonStyle) -> Self {
        if let Some(c) = style.background_color {
            self.background = c;
        }
        if let Some(c) = style.foreground_color {
            self.foreground = c;
        }
        if let Some(p) = style.padding {
            self.padding = p;
        }
        if let Some(e) = style.elevation {
            self.elevation = e;
        }
        if let Some(s) = style.minimum_size {
            self.min_size = s;
        }
        if let Some(r) = style.border_radius {
            self.radius = r;
        }
        self
    }
}

/// Builds one of the Material buttons. `label` is what assistive technology
/// should call it when the button has no text of its own — an icon button's
/// tooltip, for instance.
pub(crate) fn build_button(
    spec: ButtonSpec,
    on_pressed: Option<VoidCallback>,
    child: Widget,
    label: Option<String>,
) -> Widget {
    let described = on_pressed.clone();
    let content = DefaultTextStyle::new(
        spec.text_style.color(spec.foreground),
        IconTheme::new(IconThemeData { color: Some(spec.foreground), size: Some(spec.icon_size) }, child),
    );
    let inner = ConstrainedBox::new(
        BoxConstraints::new(spec.min_size.width, f32::INFINITY, spec.min_size.height, f32::INFINITY),
        Padding::new(spec.padding, Align::new(Alignment::CENTER, content).width_factor(1.0).height_factor(1.0)),
    );
    let mut ink = InkWell::new(inner)
        .on_tap_opt(on_pressed)
        .border_radius(BorderRadius::circular(spec.radius))
        .overlay_color(spec.foreground);
    if spec.circle {
        ink = ink.circle();
    }
    let mut material = Material::new(ink)
        .color(spec.background)
        .border_radius(BorderRadius::circular(spec.radius))
        .elevation(spec.elevation);
    if spec.circle {
        material = material.circle();
    }
    if let Some(b) = spec.border {
        material = material.border(b);
    }
    // A screen reader is told this is a button, whether it can be pressed, and
    // reads the label out of whatever is inside it.
    let mut described = crate::semantics::Semantics::new(material).button(described).merge();
    if let Some(label) = label {
        described = described.label(label);
    }
    described.into_widget()
}

macro_rules! button {
    ($(#[$doc:meta])* $name:ident, |$theme:ident, $enabled:ident| $spec:expr) => {
        $(#[$doc])*
        pub struct $name {
            child: Widget,
            on_pressed: Option<VoidCallback>,
            style: ButtonStyle,
            tooltip: Option<String>,
        }

        impl $name {
            pub fn new<M>(child: impl IntoWidget<M>) -> Self {
                $name { child: child.into_widget(), on_pressed: None, style: ButtonStyle::default(), tooltip: None }
            }

            /// Called when the button is tapped. A button without `on_pressed` is disabled.
            pub fn on_pressed(mut self, f: impl Fn() + 'static) -> Self {
                self.on_pressed = Some(Rc::new(f));
                self
            }

            pub fn style(mut self, style: ButtonStyle) -> Self {
                self.style = style;
                self
            }

            /// Text shown while hovering the button.
            pub fn tooltip(mut self, message: impl Into<String>) -> Self {
                self.tooltip = Some(message.into());
                self
            }
        }

        impl StatelessWidget for $name {
            fn build(&self, context: &mut BuildContext) -> Widget {
                let $theme = Theme::of(context);
                let $enabled = self.on_pressed.is_some();
                let spec: ButtonSpec = $spec;
                let button = build_button(
                    spec.apply(&self.style),
                    self.on_pressed.clone(),
                    self.child.clone(),
                    self.tooltip.clone(),
                );
                match &self.tooltip {
                    Some(message) => crate::material::Tooltip::new(message.clone(), button).into_widget(),
                    None => button,
                }
            }
        }
    };
}

fn disabled_fg(theme: &crate::material::ThemeData) -> Color {
    theme.color_scheme.on_surface.with_opacity(0.38)
}

fn disabled_bg(theme: &crate::material::ThemeData) -> Color {
    theme.color_scheme.on_surface.with_opacity(0.12)
}

button!(
    /// A Material 3 elevated button.
    ElevatedButton,
    |theme, enabled| ButtonSpec {
        background: if enabled { theme.color_scheme.surface_container_low } else { disabled_bg(&theme) },
        foreground: if enabled { theme.color_scheme.primary } else { disabled_fg(&theme) },
        border: None,
        radius: 20.0,
        padding: EdgeInsets::symmetric(0.0, 24.0),
        min_size: Size::new(64.0, 40.0),
        elevation: if enabled { 1.5 } else { 0.0 },
        icon_size: 18.0,
        text_style: theme.text_theme.label_large,
        circle: false,
    }
);

button!(
    /// A Material 3 filled button (high emphasis).
    FilledButton,
    |theme, enabled| ButtonSpec {
        background: if enabled { theme.color_scheme.primary } else { disabled_bg(&theme) },
        foreground: if enabled { theme.color_scheme.on_primary } else { disabled_fg(&theme) },
        border: None,
        radius: 20.0,
        padding: EdgeInsets::symmetric(0.0, 24.0),
        min_size: Size::new(64.0, 40.0),
        elevation: 0.0,
        icon_size: 18.0,
        text_style: theme.text_theme.label_large,
        circle: false,
    }
);

button!(
    /// A Material 3 outlined button (medium emphasis).
    OutlinedButton,
    |theme, enabled| ButtonSpec {
        background: Colors::TRANSPARENT,
        foreground: if enabled { theme.color_scheme.primary } else { disabled_fg(&theme) },
        border: Some(BorderSide::new(
            if enabled { theme.color_scheme.outline } else { disabled_bg(&theme) },
            1.0,
        )),
        radius: 20.0,
        padding: EdgeInsets::symmetric(0.0, 24.0),
        min_size: Size::new(64.0, 40.0),
        elevation: 0.0,
        icon_size: 18.0,
        text_style: theme.text_theme.label_large,
        circle: false,
    }
);

button!(
    /// A Material 3 text button (low emphasis).
    TextButton,
    |theme, enabled| ButtonSpec {
        background: Colors::TRANSPARENT,
        foreground: if enabled { theme.color_scheme.primary } else { disabled_fg(&theme) },
        border: None,
        radius: 20.0,
        padding: EdgeInsets::symmetric(0.0, 12.0),
        min_size: Size::new(64.0, 40.0),
        elevation: 0.0,
        icon_size: 18.0,
        text_style: theme.text_theme.label_large,
        circle: false,
    }
);

button!(
    /// A circular button showing an icon: `IconButton::new(Icon::new(Icons::ADD))`.
    IconButton,
    |theme, enabled| ButtonSpec {
        background: Colors::TRANSPARENT,
        foreground: if enabled { theme.color_scheme.on_surface_variant } else { disabled_fg(&theme) },
        border: None,
        radius: 20.0,
        padding: EdgeInsets::all(8.0),
        min_size: Size::new(40.0, 40.0),
        elevation: 0.0,
        icon_size: 24.0,
        text_style: theme.text_theme.label_large,
        circle: true,
    }
);

button!(
    /// The primary action of a screen, usually placed by `Scaffold`.
    FloatingActionButton,
    |theme, _enabled| ButtonSpec {
        background: theme.color_scheme.primary_container,
        foreground: theme.color_scheme.on_primary_container,
        border: None,
        radius: 16.0,
        padding: EdgeInsets::ZERO,
        min_size: Size::new(56.0, 56.0),
        elevation: 6.0,
        icon_size: 24.0,
        text_style: theme.text_theme.label_large,
        circle: false,
    }
);
