//! `<Input />` and `<Label />`.
//!
//! `h-9 w-full rounded-md border border-input bg-transparent px-3 py-1 text-sm
//! shadow-xs`, and on focus `border-ring ring-ring/50 ring-[3px]`. An invalid
//! field swaps both for the destructive colour, the way `aria-invalid:` does.

use std::rc::Rc;

use crust::widgets::*;

use crate::focus::{Ring, RING_WIDTH};
use crate::focus::FocusRegion;
use crate::theme::Theme;

/// `h-9`.
pub const INPUT_HEIGHT: f32 = 36.0;

/// A shadcn text field.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Widget {
/// let email = TextEditingController::new();
/// Column::new(children![
///     Label::new("Email"),
///     Input::new().controller(email.clone()).placeholder("m@example.com"),
/// ])
/// .into_widget()
/// # }
/// ```
///
/// `TextField` is the same widget under the name Flutter and Material use, so
/// code written against Material keeps building once the import changes.
pub struct Input {
    controller: Option<TextEditingController>,
    placeholder: Option<String>,
    label: Option<String>,
    obscure_text: bool,
    enabled: bool,
    invalid: bool,
    /// `w-full` by default; a field can be pinned to a width instead.
    width: Option<f32>,
    style: Option<TextStyle>,
    /// `Some(1)` is a one-line `<Input />`; [`Textarea`](crate::Textarea) sets
    /// these to make the same chrome hold several lines.
    max_lines: Option<usize>,
    min_lines: usize,
    /// `min-h-16` on a text area, and nothing on an input, which is `h-9`.
    min_height: Option<f32>,
    on_changed: Option<ValueChanged<String>>,
    on_submitted: Option<ValueChanged<String>>,
}

impl Input {
    pub fn new() -> Self {
        Input {
            controller: None,
            placeholder: None,
            label: None,
            obscure_text: false,
            enabled: true,
            invalid: false,
            width: None,
            style: None,
            max_lines: Some(1),
            min_lines: 1,
            min_height: None,
            on_changed: None,
            on_submitted: None,
        }
    }

    /// Turns the same chrome into a box that holds several lines. Not public:
    /// `<Input />` is one line, and [`Textarea`](crate::Textarea) is the one
    /// that is not.
    pub(crate) fn lines(mut self, min: usize, max: Option<usize>, min_height: f32) -> Self {
        self.min_lines = min.max(1);
        self.max_lines = max;
        self.min_height = Some(min_height);
        self
    }

    /// The text this field edits. Without one the field keeps its own.
    pub fn controller(mut self, controller: TextEditingController) -> Self {
        self.controller = Some(controller);
        self
    }

    /// `placeholder="m@example.com"`.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// A [`Label`] above the field, already spaced the way shadcn's form
    /// components space one (`grid gap-2`).
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// `type="password"`.
    pub fn password(mut self) -> Self {
        self.obscure_text = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// `aria-invalid`: the border and the ring turn destructive.
    pub fn invalid(mut self) -> Self {
        self.invalid = true;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Overrides the text style — merged over the theme's, not instead of it.
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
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

impl Default for Input {
    fn default() -> Self {
        Input::new()
    }
}

pub struct InputState {
    /// Used when the caller did not bring a controller of their own.
    own: TextEditingController,
}

impl StatefulWidget for Input {
    type State = InputState;
    fn create_state(&self) -> InputState {
        InputState { own: TextEditingController::new() }
    }
}

/// What an obscured field reads out instead of the password itself.
const BULLET: &str = "\u{2022}";

impl State for InputState {
    type Widget = Input;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let c = theme.colors;
        let focused = context.has_focus() && widget.enabled;
        let focus_id = context.element_id();
        let controller = widget.controller.clone().unwrap_or_else(|| self.own.clone());

        let base = theme.body();
        let editable = EditableText {
            read_only: false,
            controller: controller.clone(),
            style: widget.style.map(|s| base.merge(&s)).unwrap_or(base),
            cursor_color: c.foreground,
            hint_text: widget.placeholder.clone(),
            hint_style: theme.muted(),
            obscure_text: widget.obscure_text,
            on_changed: widget.on_changed.clone(),
            on_submitted: widget.on_submitted.clone(),
            focus_id: Some(focus_id),
            // `selection:bg-primary selection:text-primary-foreground`, laid
            // over the text rather than replacing it.
            selection_color: c.primary.with_opacity(0.30),
            // A password is one line whatever else was asked for.
            max_lines: if widget.obscure_text { Some(1) } else { widget.max_lines },
            min_lines: widget.min_lines,
        };
        let multiline = !widget.obscure_text && widget.max_lines != Some(1);

        // `border-input`, `focus-visible:border-ring`, `aria-invalid:border-destructive`.
        let border = if widget.invalid {
            c.destructive
        } else if focused {
            c.ring
        } else {
            c.input
        };
        // The field needs a fill of its own so the ring stays outside it.
        // shadcn writes that as `bg-transparent dark:bg-input/30`.
        let fill = if theme.dark {
            Color::alpha_blend(crate::theme::scale_alpha(c.input, 0.3), c.background)
        } else {
            c.background
        };

        let decoration = BoxDecoration::new()
            .color(fill)
            .border(Border::all(border, 1.0))
            .border_radius(BorderRadius::circular(theme.radius.md));
        let field = if multiline {
            // `min-h-16 px-3 py-2`, growing with the text. The box takes its
            // height from the lines inside it, so `height_factor` is what
            // lets it grow, and the minimum is a floor under that.
            Container::new()
                .constraints(BoxConstraints::new(0.0, f32::INFINITY, widget.min_height.unwrap_or(0.0), f32::INFINITY))
                .padding(EdgeInsets::symmetric(8.0, 12.0))
                .decoration(decoration)
                .child(Align::new(Alignment::TOP_LEFT, editable).height_factor(1.0))
        } else {
            // `h-9 px-3`, with the one line centred in it.
            Container::new()
                .height(INPUT_HEIGHT)
                .padding(EdgeInsets::symmetric(0.0, 12.0))
                .decoration(decoration)
                .child(Align::new(Alignment::CENTER_LEFT, editable).height_factor(1.0))
        };

        let ringed = Ring::new(
            focused,
            if widget.invalid { c.destructive.with_opacity(0.2) } else { theme.ring() },
            theme.radius.md,
            field,
        );

        let described = Semantics::new(FocusRegion { focus_id, child: ringed.into_widget() })
            .properties(SemanticsProperties {
                role: SemanticsRole::TextField,
                label: widget.label.clone(),
                value: Some(if widget.obscure_text {
                    BULLET.repeat(controller.text().chars().count())
                } else {
                    controller.text()
                }),
                hint: widget.placeholder.clone(),
                enabled: widget.enabled,
                focused,
                ..SemanticsProperties::default()
            })
            .merge();

        let interactive = MouseRegion::new(described).cursor(MouseCursor::Text);
        // `disabled:opacity-50 disabled:pointer-events-none`.
        let field: Widget = if widget.enabled {
            interactive.into_widget()
        } else {
            Opacity::new(0.5, IgnorePointer::new(interactive)).into_widget()
        };

        // The ring reaches three pixels past the border, so a field at the edge
        // of a column would otherwise have it clipped.
        let field: Widget = Padding::new(EdgeInsets::all(RING_WIDTH), field).into_widget();

        let sized: Widget = match widget.width {
            Some(width) => SizedBox::new().width(width + RING_WIDTH * 2.0).child(field).into_widget(),
            None => field,
        };

        match &widget.label {
            // `grid gap-2`: the label sits directly above its field.
            Some(label) => Column::new(children![
                Padding::new(EdgeInsets::only().left(RING_WIDTH).bottom(2.0), Label::new(label.clone())),
                sized,
            ])
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min)
            .into_widget(),
            None => sized,
        }
    }
}

/// `<Label />`: `text-sm leading-none font-medium`.
pub struct Label {
    text: String,
    /// `peer-disabled:opacity-50`.
    enabled: bool,
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Label { text: text.into(), enabled: true }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl StatelessWidget for Label {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let text = Text::new(self.text.clone()).style(
            theme.font(TextStyle::new())
                .font_size(theme.text.sm)
                .font_weight(FontWeight::W500)
                .color(theme.colors.foreground)
                .height(1.0),
        );
        if self.enabled {
            text.into_widget()
        } else {
            Opacity::new(0.5, text).into_widget()
        }
    }
}
