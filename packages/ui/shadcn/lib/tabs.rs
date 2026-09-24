//! `<Tabs />`.
//!
//! The list is `bg-muted inline-flex h-9 w-fit rounded-lg p-[3px]`; the active
//! trigger is `bg-background rounded-md shadow-sm`, which makes it look lifted
//! out of the strip rather than painted on it.

use std::rc::Rc;

use crust::widgets::*;

use crate::theme::Theme;

/// `h-9` on the list.
pub const TABS_HEIGHT: f32 = 36.0;
/// `p-[3px]` around the triggers.
pub const TABS_INSET: f32 = 3.0;

/// One tab: its label and what it shows.
pub struct Tab {
    label: String,
    content: Option<Widget>,
}

impl Tab {
    pub fn new(label: impl Into<String>) -> Self {
        Tab { label: label.into(), content: None }
    }

    /// `<TabsContent />`: what this tab shows when it is the selected one.
    pub fn content<M>(mut self, content: impl IntoWidget<M>) -> Self {
        self.content = Some(content.into_widget());
        self
    }
}

/// A tab strip with the selected tab's content under it.
///
/// The selected index is the caller's state, the way `value` is in shadcn:
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo(selected: usize) -> Tabs {
/// Tabs::new(selected)
///     .tab(Tab::new("Account").content(Text::new("Your account.")))
///     .tab(Tab::new("Password").content(Text::new("Change it here.")))
///     .on_changed(|_index| ())
/// # }
/// ```
pub struct Tabs {
    selected: usize,
    tabs: Vec<Tab>,
    on_changed: Option<ValueChanged<usize>>,
    /// `w-full` on the list, instead of `w-fit`.
    block: bool,
}

impl Tabs {
    pub fn new(selected: usize) -> Self {
        Tabs { selected, tabs: Vec::new(), on_changed: None, block: false }
    }

    pub fn tab(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }

    pub fn tabs(mut self, tabs: Vec<Tab>) -> Self {
        self.tabs = tabs;
        self
    }

    pub fn on_changed(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }

    /// The strip fills its width and the tabs share it equally.
    pub fn block(mut self) -> Self {
        self.block = true;
        self
    }
}

#[derive(Default)]
pub struct TabsState {
    hovered: Option<usize>,
}

impl StatefulWidget for Tabs {
    type State = TabsState;
    fn create_state(&self) -> TabsState {
        TabsState::default()
    }
}

impl State for TabsState {
    type Widget = Tabs;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let c = theme.colors;
        let enter = context.set_state_with(|s, index: usize| s.hovered = Some(index));

        let triggers: Vec<Widget> = widget
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let active = index == widget.selected;
                let hovered = self.hovered == Some(index);
                // `text-muted-foreground` until it is the one selected —
                // and hovering an inactive tab brings its label up too.
                let foreground = if active || hovered { c.foreground } else { c.muted_foreground };
                let mut decoration = BoxDecoration::new().border_radius(BorderRadius::circular(theme.radius.md));
                if active {
                    // `data-[state=active]:bg-background shadow-sm`.
                    decoration = decoration.color(c.background).box_shadow(vec![BoxShadow::new(
                        Colors::BLACK.with_opacity(if theme.dark { 0.4 } else { 0.08 }),
                        2.0,
                    )]);
                }

                let trigger = Container::new()
                    .padding(EdgeInsets::symmetric(0.0, 10.0))
                    .alignment(Alignment::CENTER)
                    .decoration(decoration)
                    .child(Text::new(tab.label.clone()).style(
                        theme.font(TextStyle::new())
                            .font_size(theme.text.sm)
                            .font_weight(FontWeight::W500)
                            .color(foreground)
                            .height(1.0),
                    ));

                let enter = enter.clone();
                let on_changed = widget.on_changed.clone();
                let tappable = MouseRegion::new(
                    GestureDetector::new(trigger)
                        .behavior(HitTestBehavior::Opaque)
                        .on_tap(move || {
                            if let Some(f) = &on_changed {
                                f(index)
                            }
                        }),
                )
                .cursor(MouseCursor::Click)
                .on_enter(move || enter(index));

                let described = Semantics::new(tappable)
                    .properties(SemanticsProperties {
                        role: SemanticsRole::Tab,
                        label: Some(tab.label.clone()),
                        selected: Some(active),
                        enabled: widget.on_changed.is_some(),
                        ..SemanticsProperties::default()
                    })
                    .merge()
                    .into_widget();

                if widget.block {
                    Expanded::new(described).into_widget()
                } else {
                    described
                }
            })
            .collect();

        let list = Container::new()
            .height(TABS_HEIGHT)
            .padding(EdgeInsets::all(TABS_INSET))
            .decoration(
                BoxDecoration::new().color(c.muted).border_radius(BorderRadius::circular(theme.radius.lg)),
            )
            .child(
                Row::new(triggers)
                    .main_axis_size(if widget.block { MainAxisSize::Max } else { MainAxisSize::Min })
                    .cross_axis_alignment(CrossAxisAlignment::Stretch),
            );

        let list: Widget =
            MouseRegion::new(list).on_exit(context.set_state(|s| s.hovered = None)).into_widget();
        // `w-fit`: the strip is as wide as its tabs unless it was told otherwise.
        let list: Widget = if widget.block {
            list
        } else {
            Align::new(Alignment::CENTER_LEFT, list).width_factor(1.0).height_factor(1.0).into_widget()
        };

        let content: Option<&Widget> = widget.tabs.get(widget.selected).and_then(|t| t.content.as_ref());
        match content {
            // `mt-2` between the strip and what it selects.
            Some(content) => Column::new(children![list, SizedBox::new().height(8.0), content.clone()])
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .main_axis_size(MainAxisSize::Min)
                .into_widget(),
            None => list,
        }
    }
}
