//! `<Dialog />` and `<AlertDialog />`.
//!
//! `fixed top-[50%] left-[50%] z-50 grid w-full max-w-[calc(100%-2rem)]
//! translate-x-[-50%] translate-y-[-50%] gap-4 rounded-lg border p-6
//! shadow-lg`, over `bg-black/50` — a card in the middle of the page with the
//! page dimmed behind it.
//!
//! A dialog is not part of the page that opened it: it goes into the
//! [`Overlay`], so it escapes whatever clip, scroll view or column that page
//! is made of.
//!
//! ```no_run
//! use shadcn_ui::*;
//!
//! # fn demo(context: &mut BuildContext) {
//! Dialog::new()
//!     .title("Are you sure?")
//!     .description("This cannot be undone.")
//!     .action(Button::new("Delete").destructive())
//!     .show(context);
//! # }
//! ```
//!
//! `show` hands back an [`OverlayEntry`], so a dialog can also be closed by
//! whatever opened it. The buttons close it themselves.

use std::rc::Rc;

use crust::widgets::*;

use crate::button::Button;
use crate::card::spaced_column;
use crate::theme::Theme;

/// `max-w-lg` on a dialog, which is where shadcn stops it growing.
pub const DIALOG_WIDTH: f32 = 512.0;
/// `p-6`.
pub const DIALOG_PADDING: f32 = 24.0;
/// `bg-black/50` behind it.
pub const SCRIM_OPACITY: f32 = 0.5;

/// One of the buttons along the bottom of a dialog.
struct Action {
    button: Button,
    /// Whether pressing it closes the dialog. Everything does by default.
    closes: bool,
}

/// A shadcn dialog. See the [module documentation](self).
pub struct Dialog {
    title: Option<String>,
    description: Option<String>,
    content: Vec<Widget>,
    actions: Vec<Action>,
    width: f32,
    /// `onOpenChange` territory: whether a click on the dimmed page closes it.
    dismissible: bool,
    on_dismissed: Option<VoidCallback>,
}

impl Dialog {
    pub fn new() -> Self {
        Dialog {
            title: None,
            description: None,
            content: Vec::new(),
            actions: Vec::new(),
            width: DIALOG_WIDTH,
            dismissible: true,
            on_dismissed: None,
        }
    }

    /// `<DialogTitle />`.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// `<DialogDescription />`, in muted text under the title.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Anything between the description and the buttons — a form, usually.
    pub fn content(mut self, content: Vec<Widget>) -> Self {
        self.content = content;
        self
    }

    /// `<DialogFooter />`: a button along the bottom. Pressing it runs its own
    /// handler and then closes the dialog.
    pub fn action(mut self, button: Button) -> Self {
        self.actions.push(Action { button, closes: true });
        self
    }

    /// A button that does **not** close the dialog — one that starts something
    /// the dialog then reports on.
    pub fn action_keeping_open(mut self, button: Button) -> Self {
        self.actions.push(Action { button, closes: false });
        self
    }

    /// `max-w-lg` by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Stops a click on the dimmed page, or the back button, from closing it —
    /// for the one that has to be answered.
    pub fn not_dismissible(mut self) -> Self {
        self.dismissible = false;
        self
    }

    /// Called when it closes any way other than through one of its buttons.
    pub fn on_dismissed(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismissed = Some(Rc::new(f));
        self
    }

    /// Puts it on the screen, and hands back the handle that takes it away.
    ///
    /// Needs an [`Overlay`] above `context`, which [`Shadcn`](crate::Shadcn)
    /// and `MaterialApp` both provide.
    pub fn show(self, context: &impl ReadContext) -> OverlayEntry {
        let overlay = Overlay::of(context);
        let dialog = Rc::new(self);
        // The handle has to be inside what it closes, so the entry is made
        // first and filled in through a cell.
        let slot: Rc<std::cell::RefCell<Option<OverlayEntry>>> = Default::default();
        let fill = slot.clone();
        let entry = overlay.insert(move |cx| {
            let theme = Theme::of(cx);
            let close = {
                let slot = fill.clone();
                let on_dismissed = dialog.on_dismissed.clone();
                move |dismissed: bool| {
                    if let Some(entry) = slot.borrow().as_ref() {
                        entry.remove();
                    }
                    if dismissed {
                        if let Some(f) = &on_dismissed {
                            f();
                        }
                    }
                }
            };
            dialog.layer(&theme, close)
        });
        *slot.borrow_mut() = Some(entry.clone());
        entry
    }
}

impl Default for Dialog {
    fn default() -> Self {
        Dialog::new()
    }
}

impl Dialog {
    /// The scrim, and the card centred on it.
    fn layer(&self, theme: &Theme, close: impl Fn(bool) + Clone + 'static) -> Widget {
        let c = theme.colors;

        let mut body: Vec<Widget> = Vec::new();
        if let Some(title) = &self.title {
            body.push(
                Text::new(title.clone())
                    .style(
                        theme
                            .font(TextStyle::new())
                            .font_size(theme.text.base)
                            .font_weight(FontWeight::W600)
                            .color(c.card_foreground)
                            .height(1.2),
                    )
                    .into_widget(),
            );
        }
        if let Some(description) = &self.description {
            body.push(Text::new(description.clone()).style(theme.muted()).into_widget());
        }
        body.extend(self.content.iter().cloned());

        if !self.actions.is_empty() {
            // `sm:justify-end`: the buttons sit at the right, in the order
            // they were given, with the last one the one you mean.
            let mut row: Vec<Widget> = Vec::new();
            for action in &self.actions {
                if !row.is_empty() {
                    row.push(SizedBox::new().width(8.0).into_widget());
                }
                let close = close.clone();
                let closes = action.closes;
                row.push(
                    action
                        .button
                        .clone()
                        .on_pressed_before(move || {
                            if closes {
                                // Not a dismissal: the dialog was answered.
                                close(false);
                            }
                        })
                        .into_widget(),
                );
            }
            body.push(
                Row::new(row).main_axis_alignment(MainAxisAlignment::End).into_widget(),
            );
        }

        // `gap-4` between the pieces of a dialog.
        let card = Container::new()
            .padding(EdgeInsets::all(DIALOG_PADDING))
            .decoration(
                BoxDecoration::new()
                    .color(c.card)
                    .border(Border::all(c.border, 1.0))
                    .border_radius(BorderRadius::circular(theme.radius.lg))
                    // `shadow-lg`, which is what lifts it off the dimmed page.
                    .box_shadow(vec![BoxShadow::new(
                        Colors::BLACK.with_opacity(if theme.dark { 0.6 } else { 0.18 }),
                        10.0,
                    )]),
            )
            .child(
                Column::new(spaced_column(body, 16.0))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .main_axis_size(MainAxisSize::Min),
            );

        // The card swallows taps so a click inside it does not reach the
        // scrim and close the thing you are using.
        let card = GestureDetector::new(
            ConstrainedBox::new(BoxConstraints::new(0.0, self.width, 0.0, f32::INFINITY), card),
        )
        .behavior(HitTestBehavior::Opaque)
        .on_tap(|| {});

        let dismissible = self.dismissible;
        let scrim_close = close.clone();
        let scrim = GestureDetector::new(ColoredBox::new(
            Colors::BLACK.with_opacity(SCRIM_OPACITY),
            SizedBox::expand(),
        ))
        .behavior(HitTestBehavior::Opaque)
        .on_tap(move || {
            if dismissible {
                scrim_close(true);
            }
        });

        Stack::new(children![scrim, Center::new(Padding::new(EdgeInsets::all(16.0), card))])
            .fit(StackFit::Expand)
            .into_widget()
    }
}

/// `<AlertDialog />`: the one that has to be answered, so the dimmed page does
/// not close it.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo(context: &mut BuildContext, delete: impl Fn() + 'static) {
/// AlertDialog::new("Are you absolutely sure?")
///     .description("This permanently deletes your account.")
///     .cancel("Cancel")
///     .confirm(Button::new("Continue").destructive().on_pressed(delete))
///     .show(context);
/// # }
/// ```
pub struct AlertDialog {
    dialog: Dialog,
}

impl AlertDialog {
    pub fn new(title: impl Into<String>) -> Self {
        AlertDialog { dialog: Dialog::new().title(title).not_dismissible() }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.dialog = self.dialog.description(description);
        self
    }

    /// `<AlertDialogCancel />`: an outline button that just closes it.
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.dialog = self.dialog.action(Button::new(label).outline().on_pressed(|| ()));
        self
    }

    /// `<AlertDialogAction />`: the button that does the thing.
    pub fn confirm(mut self, button: Button) -> Self {
        self.dialog = self.dialog.action(button);
        self
    }

    pub fn content(mut self, content: Vec<Widget>) -> Self {
        self.dialog = self.dialog.content(content);
        self
    }

    pub fn show(self, context: &impl ReadContext) -> OverlayEntry {
        self.dialog.show(context)
    }
}
