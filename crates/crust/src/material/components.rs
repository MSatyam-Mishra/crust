//! Cards, list tiles, dividers, selection controls and text fields.

use std::rc::Rc;

use crate::canvas::{Canvas, Path};
use crate::color::Color;
use crate::decoration::{BorderSide, BoxDecoration, Border};
use crate::framework::{
    BuildContext, IntoWidget, RenderObjectWidget, State, StateContext, StatefulWidget, StatelessWidget, ValueChanged,
    VoidCallback, Widget,
};
use crate::geometry::{Alignment, BorderRadius, BoxConstraints, EdgeInsets, Offset, Rect, Size};
use crate::input::MouseCursor;
use crate::material::buttons::{InkWell, Material};
use crate::material::theme::Theme;
use crate::render::{HitTarget, HitTestResult, RenderObject};
use crate::text::TextStyle;
use crate::widgets::{
    Align, Center, Column, ConstrainedBox, Container, CrossAxisAlignment, CustomPaint, DefaultTextStyle, EditableText,
    Expanded, IconTheme, IconThemeData, MainAxisSize, MouseRegion, Padding, Row, SizedBox, Text,
    TextEditingController,
};

// ---------------------------------------------------------------------------
// Card
// ---------------------------------------------------------------------------

/// A Material card: a slightly elevated, rounded surface.
pub struct Card {
    child: Widget,
    color: Option<Color>,
    elevation: f32,
    margin: EdgeInsets,
}

impl Card {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        Card { child: child.into_widget(), color: None, elevation: 1.0, margin: EdgeInsets::all(4.0) }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn elevation(mut self, elevation: f32) -> Self {
        self.elevation = elevation;
        self
    }

    pub fn margin(mut self, margin: EdgeInsets) -> Self {
        self.margin = margin;
        self
    }
}

impl StatelessWidget for Card {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        Padding::new(
            self.margin,
            Material::new(self.child.clone())
                .color(self.color.unwrap_or(theme.color_scheme.surface_container_low))
                .border_radius(BorderRadius::circular(12.0))
                .elevation(self.elevation),
        )
        .into_widget()
    }
}

// ---------------------------------------------------------------------------
// Divider
// ---------------------------------------------------------------------------

pub struct Divider {
    height: f32,
    thickness: f32,
    indent: f32,
    end_indent: f32,
    color: Option<Color>,
}

impl Divider {
    pub fn new() -> Self {
        Divider { height: 16.0, thickness: 1.0, indent: 0.0, end_indent: 0.0, color: None }
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }

    pub fn thickness(mut self, t: f32) -> Self {
        self.thickness = t;
        self
    }

    pub fn indent(mut self, v: f32) -> Self {
        self.indent = v;
        self
    }

    pub fn end_indent(mut self, v: f32) -> Self {
        self.end_indent = v;
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
}

impl Default for Divider {
    fn default() -> Self {
        Self::new()
    }
}

impl StatelessWidget for Divider {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let color = self.color.unwrap_or(Theme::of(context).color_scheme.outline_variant);
        SizedBox::new()
            .height(self.height)
            .child(Center::new(
                Container::new()
                    .height(self.thickness)
                    .margin(EdgeInsets::only().left(self.indent).right(self.end_indent))
                    .color(color),
            ))
            .into_widget()
    }
}

// ---------------------------------------------------------------------------
// ListTile
// ---------------------------------------------------------------------------

/// A single fixed-height row with optional leading/trailing widgets.
#[derive(Default)]
pub struct ListTile {
    leading: Option<Widget>,
    title: Option<Widget>,
    subtitle: Option<Widget>,
    trailing: Option<Widget>,
    on_tap: Option<VoidCallback>,
}

impl ListTile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn leading<M>(mut self, w: impl IntoWidget<M>) -> Self {
        self.leading = Some(w.into_widget());
        self
    }

    pub fn title<M>(mut self, w: impl IntoWidget<M>) -> Self {
        self.title = Some(w.into_widget());
        self
    }

    pub fn subtitle<M>(mut self, w: impl IntoWidget<M>) -> Self {
        self.subtitle = Some(w.into_widget());
        self
    }

    pub fn trailing<M>(mut self, w: impl IntoWidget<M>) -> Self {
        self.trailing = Some(w.into_widget());
        self
    }

    pub fn on_tap(mut self, f: impl Fn() + 'static) -> Self {
        self.on_tap = Some(Rc::new(f));
        self
    }
}

impl StatelessWidget for ListTile {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let cs = theme.color_scheme;
        let icon_theme = IconThemeData { color: Some(cs.on_surface_variant), size: Some(24.0) };

        let mut row = Vec::new();
        if let Some(leading) = &self.leading {
            row.push(
                Padding::new(EdgeInsets::only().right(16.0), IconTheme::new(icon_theme, leading.clone())).into_widget(),
            );
        }
        let mut texts = Vec::new();
        if let Some(title) = &self.title {
            texts.push(DefaultTextStyle::new(theme.text_theme.body_large.color(cs.on_surface), title.clone()).into_widget());
        }
        if let Some(subtitle) = &self.subtitle {
            texts.push(
                DefaultTextStyle::new(theme.text_theme.body_medium.color(cs.on_surface_variant), subtitle.clone())
                    .into_widget(),
            );
        }
        row.push(
            Expanded::new(
                Column::new(texts).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min),
            )
            .into_widget(),
        );
        if let Some(trailing) = &self.trailing {
            row.push(
                Padding::new(
                    EdgeInsets::only().left(16.0),
                    IconTheme::new(
                        icon_theme,
                        DefaultTextStyle::new(theme.text_theme.label_small.color(cs.on_surface_variant), trailing.clone()),
                    ),
                )
                .into_widget(),
            );
        }

        let content = ConstrainedBox::new(
            BoxConstraints::new(0.0, f32::INFINITY, 56.0, f32::INFINITY),
            Padding::new(EdgeInsets::symmetric(8.0, 16.0), Row::new(row)),
        );
        // A row is read as one thing — "Inbox, 3 new messages" — rather than as
        // each of its pieces in turn.
        match &self.on_tap {
            Some(cb) => crate::semantics::Semantics::new(
                InkWell::new(content).on_tap_opt(Some(cb.clone())),
            )
            .properties(crate::semantics::Properties {
                role: crate::semantics::Role::ListItem,
                on_tap: Some(cb.clone()),
                enabled: true,
                merge_children: true,
                ..crate::semantics::Properties::default()
            })
            .into_widget(),
            None => crate::semantics::Semantics::new(content)
                .role(crate::semantics::Role::ListItem)
                .merge()
                .into_widget(),
        }
    }
}

// ---------------------------------------------------------------------------
// CircleAvatar
// ---------------------------------------------------------------------------

pub struct CircleAvatar {
    child: Option<Widget>,
    radius: f32,
    background_color: Option<Color>,
    foreground_color: Option<Color>,
}

impl CircleAvatar {
    pub fn new() -> Self {
        CircleAvatar { child: None, radius: 20.0, background_color: None, foreground_color: None }
    }

    pub fn child<M>(mut self, child: impl IntoWidget<M>) -> Self {
        self.child = Some(child.into_widget());
        self
    }

    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }

    pub fn background_color(mut self, c: Color) -> Self {
        self.background_color = Some(c);
        self
    }

    pub fn foreground_color(mut self, c: Color) -> Self {
        self.foreground_color = Some(c);
        self
    }
}

impl Default for CircleAvatar {
    fn default() -> Self {
        Self::new()
    }
}

impl StatelessWidget for CircleAvatar {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let bg = self.background_color.unwrap_or(theme.color_scheme.primary_container);
        let fg = self.foreground_color.unwrap_or(theme.color_scheme.on_primary_container);
        let child = self.child.clone().unwrap_or_else(|| SizedBox::shrink().into_widget());
        SizedBox::square(self.radius * 2.0)
            .child(
                Material::new(Center::new(DefaultTextStyle::new(
                    theme.text_theme.title_medium.color(fg),
                    IconTheme::new(IconThemeData { color: Some(fg), size: None }, child),
                )))
                .color(bg)
                .circle(),
            )
            .into_widget()
    }
}

// ---------------------------------------------------------------------------
// Checkbox / Switch
// ---------------------------------------------------------------------------

/// A Material checkbox: `Checkbox::new(value).on_changed(context.set_state_with(|s, v| s.done = v))`.
pub struct Checkbox {
    value: bool,
    on_changed: Option<ValueChanged<bool>>,
    active_color: Option<Color>,
}

impl Checkbox {
    pub fn new(value: bool) -> Self {
        Checkbox { value, on_changed: None, active_color: None }
    }

    pub fn on_changed(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }

    pub fn active_color(mut self, c: Color) -> Self {
        self.active_color = Some(c);
        self
    }
}

impl StatelessWidget for Checkbox {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let cs = Theme::of(context).color_scheme;
        let enabled = self.on_changed.is_some();
        let value = self.value;
        let active = if enabled { self.active_color.unwrap_or(cs.primary) } else { cs.on_surface.with_opacity(0.38) };
        let border = if enabled { cs.on_surface_variant } else { cs.on_surface.with_opacity(0.38) };
        let check = cs.on_primary;
        let painter = move |canvas: &mut Canvas, rect: Rect| {
            let c = rect.center();
            let b = Rect::from_ltwh(c.dx - 9.0, c.dy - 9.0, 18.0, 18.0);
            if value {
                canvas.draw_rrect(b, 2.0, active);
                let mut p = Path::new();
                p.move_to(b.left + 4.0, b.top + 9.5).line_to(b.left + 7.5, b.top + 13.0).line_to(b.left + 14.0, b.top + 5.5);
                canvas.stroke_path(&p, check, 2.0);
            } else {
                canvas.stroke_rrect(b, 2.0, border, 2.0);
            }
        };
        let on_changed = self.on_changed.clone();
        let tap = on_changed.map(|cb| Rc::new(move || cb(!value)) as VoidCallback);
        crate::semantics::Semantics::new(
            InkWell::new(SizedBox::square(40.0).child(CustomPaint::new(painter)))
                .on_tap_opt(tap.clone())
                .overlay_color(active)
                .circle(),
        )
        .properties(crate::semantics::Properties {
            role: crate::semantics::Role::CheckBox,
            checked: Some(value),
            enabled,
            on_tap: tap,
            ..crate::semantics::Properties::default()
        })
        .into_widget()
    }
}

/// A Material 3 switch.
pub struct Switch {
    value: bool,
    on_changed: Option<ValueChanged<bool>>,
}

impl Switch {
    pub fn new(value: bool) -> Self {
        Switch { value, on_changed: None }
    }

    pub fn on_changed(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

impl StatelessWidget for Switch {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let cs = Theme::of(context).color_scheme;
        let value = self.value;
        let enabled = self.on_changed.is_some();
        let dim = |c: Color| if enabled { c } else { c.with_opacity(0.38) };
        let (track, thumb, outline) = if value {
            (dim(cs.primary), dim(cs.on_primary), None)
        } else {
            (dim(cs.surface_container_highest), dim(cs.outline), Some(dim(cs.outline)))
        };
        let painter = move |canvas: &mut Canvas, rect: Rect| {
            let c = rect.center();
            let t = Rect::from_ltwh(c.dx - 26.0, c.dy - 16.0, 52.0, 32.0);
            canvas.draw_rrect(t, 16.0, track);
            if let Some(o) = outline {
                canvas.stroke_rrect(t, 16.0, o, 2.0);
            }
            let (x, r) = if value { (t.right() - 16.0, 12.0) } else { (t.left + 16.0, 8.0) };
            canvas.draw_circle(Offset::new(x, c.dy), r, thumb);
        };
        let on_changed = self.on_changed.clone();
        let tap = on_changed.map(|cb| Rc::new(move || cb(!value)) as VoidCallback);
        crate::semantics::Semantics::new(
            InkWell::new(SizedBox::from_size(60.0, 40.0).child(CustomPaint::new(painter)))
                .on_tap_opt(tap.clone())
                .border_radius(BorderRadius::circular(20.0))
                .overlay_color(cs.primary),
        )
        .properties(crate::semantics::Properties {
            role: crate::semantics::Role::Switch,
            checked: Some(value),
            enabled,
            on_tap: tap,
            ..crate::semantics::Properties::default()
        })
        .into_widget()
    }
}

// ---------------------------------------------------------------------------
// TextField
// ---------------------------------------------------------------------------

/// Label/hint configuration for a [`TextField`].
#[derive(Clone, Debug, Default)]
pub struct InputDecoration {
    pub hint_text: Option<String>,
    pub label_text: Option<String>,
}

impl InputDecoration {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn hint_text(mut self, text: impl Into<String>) -> Self {
        self.hint_text = Some(text.into());
        self
    }

    pub fn label_text(mut self, text: impl Into<String>) -> Self {
        self.label_text = Some(text.into());
        self
    }
}

/// A Material text input field (outlined style).
pub struct TextField {
    controller: Option<TextEditingController>,
    decoration: InputDecoration,
    style: Option<TextStyle>,
    obscure_text: bool,
    /// One line by default, as in Flutter. `None` grows with the text.
    max_lines: Option<usize>,
    min_lines: usize,
    on_changed: Option<ValueChanged<String>>,
    on_submitted: Option<ValueChanged<String>>,
}

impl TextField {
    pub fn new() -> Self {
        TextField {
            controller: None,
            decoration: InputDecoration::default(),
            style: None,
            obscure_text: false,
            max_lines: Some(1),
            min_lines: 1,
            on_changed: None,
            on_submitted: None,
        }
    }

    /// How many lines the field may grow to, as Flutter's `maxLines`.
    ///
    /// `Some(1)`, the default, is a single-line field where Enter submits.
    /// Anything else makes it a text area: the text wraps, Enter puts in a
    /// newline, and the up and down arrows move between lines. `None` grows
    /// for as long as the text does.
    ///
    /// ```no_run
    /// use crust::material::*;
    ///
    /// # fn demo() -> TextField {
    /// TextField::new().max_lines(None).min_lines(3)
    /// # }
    /// ```
    pub fn max_lines(mut self, lines: Option<usize>) -> Self {
        self.max_lines = lines;
        self
    }

    /// How tall the field is before anything is typed, as Flutter's `minLines`.
    pub fn min_lines(mut self, lines: usize) -> Self {
        self.min_lines = lines.max(1);
        if self.max_lines == Some(1) && lines > 1 {
            // Asking for several lines to start with is asking for a field
            // that holds several.
            self.max_lines = None;
        }
        self
    }

    pub fn controller(mut self, controller: TextEditingController) -> Self {
        self.controller = Some(controller);
        self
    }

    pub fn decoration(mut self, decoration: InputDecoration) -> Self {
        self.decoration = decoration;
        self
    }

    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub fn obscure_text(mut self, obscure: bool) -> Self {
        self.obscure_text = obscure;
        self
    }

    pub fn on_changed(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }

    pub fn on_submitted(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_submitted = Some(Rc::new(f));
        self
    }
}

impl Default for TextField {
    fn default() -> Self {
        Self::new()
    }
}

pub struct TextFieldState {
    fallback_controller: TextEditingController,
}

impl StatefulWidget for TextField {
    type State = TextFieldState;
    fn create_state(&self) -> TextFieldState {
        TextFieldState { fallback_controller: TextEditingController::new() }
    }
}

/// What an obscured field reads out instead of the password itself.
const BULLET: &str = "\u{2022}";

impl TextFieldState {
    /// What is in the field right now.
    fn current_text(&self, widget: &TextField) -> String {
        widget.controller.clone().unwrap_or_else(|| self.fallback_controller.clone()).text()
    }

    fn text_length(&self, widget: &TextField) -> usize {
        self.current_text(widget).chars().count()
    }
}

impl State for TextFieldState {
    type Widget = TextField;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let cs = theme.color_scheme;
        let focused = context.has_focus();
        let focus_id = context.element_id();
        let controller = widget.controller.clone().unwrap_or_else(|| self.fallback_controller.clone());

        let base_style = theme.text_theme.body_large.color(cs.on_surface);
        let editable = EditableText {
            read_only: false,
            controller,
            style: widget.style.map(|s| base_style.merge(&s)).unwrap_or(base_style),
            cursor_color: cs.primary,
            hint_text: widget.decoration.hint_text.clone(),
            hint_style: theme.text_theme.body_large.color(cs.on_surface_variant),
            obscure_text: widget.obscure_text,
            on_changed: widget.on_changed.clone(),
            on_submitted: widget.on_submitted.clone(),
            focus_id: Some(focus_id),
            // The Material selection tint is the primary colour at low opacity.
            selection_color: cs.primary.with_opacity(0.35),
            // An obscured field is a password, which is one line whatever was
            // asked for: bullets across three lines help nobody.
            max_lines: if widget.obscure_text { Some(1) } else { widget.max_lines },
            min_lines: widget.min_lines,
        };
        // What a screen reader says about the field: its label, what is in it,
        // and the hint when it is empty.
        let described = crate::semantics::Properties {
            role: crate::semantics::Role::TextField,
            label: widget.decoration.label_text.clone(),
            value: Some(if widget.obscure_text {
                BULLET.repeat(self.text_length(widget))
            } else {
                self.current_text(widget)
            }),
            hint: widget.decoration.hint_text.clone(),
            enabled: true,
            focused,
            ..crate::semantics::Properties::default()
        };
        let border = if focused { BorderSide::new(cs.primary, 2.0) } else { BorderSide::new(cs.outline, 1.0) };
        let field = FocusRegion {
            focus_id,
            child: MouseRegion::new(
                Container::new()
                    .decoration(BoxDecoration::new().border(Border { side: border }).border_radius(BorderRadius::circular(4.0)))
                    .padding(EdgeInsets::symmetric(14.0, 16.0))
                    .child(Align::new(Alignment::CENTER_LEFT, editable).height_factor(1.0)),
            )
            .cursor(MouseCursor::Text)
            .into_widget(),
        };

        let field = crate::semantics::Semantics::new(field).properties(described).merge().into_widget();
        match &widget.decoration.label_text {
            Some(label) => Column::new(crate::children![
                Padding::new(
                    EdgeInsets::only().left(4.0).bottom(6.0),
                    Text::new(label.clone()).style(
                        theme.text_theme.body_small.color(if focused { cs.primary } else { cs.on_surface_variant })
                    ),
                ),
                field,
            ])
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min)
            .into_widget(),
            None => field.into_widget(),
        }
    }
}

/// Makes its whole area focus the enclosing element when clicked.
struct FocusRegion {
    focus_id: crate::framework::ElementId,
    child: Widget,
}

impl RenderObjectWidget for FocusRegion {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderFocusRegion { id: self.focus_id, child: cx.build_child(0, &self.child) })
    }
}

struct RenderFocusRegion {
    id: crate::framework::ElementId,
    child: Box<dyn RenderObject>,
}

impl RenderObject for RenderFocusRegion {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.child.layout(c)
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
        // The inner EditableText already registered the right focus id; otherwise register ours.
        if !result.entries[before..].iter().any(|e| matches!(e.target, HitTarget::Focus)) {
            result.add(self.id, HitTarget::Focus);
        }
        true
    }
}
