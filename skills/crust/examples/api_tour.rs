//! Every call the reference files mention, in one file that has to compile.
//!
//! This is not a pretty app — it is the guard rail. If an API is renamed or
//! removed, `tools/check-skill-examples.py` fails here, and the documentation
//! that points an agent at it gets fixed before anyone is misled.

use crust::material::*;
use crust::time::Duration;

#[crust::main]
fn main() {
    run_app(Tour);
}

struct Tour;

impl StatelessWidget for Tour {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .title("Tour")
            .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
            // Named routes are declared one at a time.
            .route("/settings", |_context| Badge { count: 1 })
            .initial_route("/")
            .home(TourPage)
            .into_widget()
    }
}

/// A widget of one's own, built from its fields alone.
struct Badge {
    count: i32,
}

impl StatelessWidget for Badge {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        Container::new()
            .padding(EdgeInsets::symmetric(2.0, 8.0))
            .decoration(
                BoxDecoration::new()
                    .color(theme.color_scheme.error)
                    .border_radius(BorderRadius::circular(10.0)),
            )
            .child(Text::new(self.count.to_string()))
            .into_widget()
    }
}

struct TourPage;

struct TourPageState {
    count: i32,
    dark: bool,
    big: bool,
    text: String,
    seconds: i32,
    field: TextEditingController,
    scroll: ScrollController,
    pulse: AnimationController,
    users: Task<Result<Json, String>>,
}

impl StatefulWidget for TourPage {
    type State = TourPageState;

    fn create_state(&self) -> TourPageState {
        TourPageState {
            count: 0,
            dark: false,
            big: false,
            text: String::new(),
            seconds: 0,
            field: TextEditingController::new(),
            scroll: ScrollController::new(),
            pulse: AnimationController::default(),
            users: fetch(),
        }
    }
}

fn fetch() -> Task<Result<Json, String>> {
    Task::new(async {
        let response = Http::new()
            .get("https://example.com/users")
            .await
            .map_err(|e: HttpException| e.to_string())?;
        Ok(response.data)
    })
}

impl State for TourPageState {
    type Widget = TourPage;

    fn init_state(&mut self, _widget: &TourPage) {
        self.pulse = AnimationController::new(Duration::from_millis(900));
        self.pulse.repeat_reverse();
    }

    fn did_update_widget(&mut self, _new: &TourPage, _old: &TourPage) {}

    fn dispose(&mut self) {
        self.pulse.dispose();
    }

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);
        let navigator = Navigator::of(context);

        // Changing state, in and out of `build`.
        let bump = context.set_state(|state: &mut TourPageState| state.count += 1);
        let set_dark = context.set_state_with(|state: &mut TourPageState, on: bool| state.dark = on);
        let handle = context.state_handle();
        spawn(async move {
            delayed(Duration::from_secs(1)).await;
            handle.set_state(|state: &mut TourPageState| state.seconds += 1);
        });
        let typed = context.set_state_with(|state: &mut TourPageState, text: String| state.text = text);

        // Scrolling from code.
        let scroll = self.scroll.clone();
        let to_end = move || {
            let end = scroll.max_scroll_extent();
            scroll.animate_to(end, Duration::from_millis(400), Curves::EASE_OUT);
            scroll.jump_to(0.0);
            scroll.scroll_to_end();
            let _ = scroll.offset();
        };

        // Styles, and varying one.
        let title = theme.text_theme.title_large.copy_with().font_size(28.0).color(theme.color_scheme.primary);
        let subtitle = TextStyle::new()
            .font_size(14.0)
            .font_weight(FontWeight::BOLD)
            .font_family("Pacifico")
            .letter_spacing(0.5)
            .height(1.4);

        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new(format!("Tour ({}s)", self.seconds))))
            .body(SafeArea::new(SingleChildScrollView::new(
                Padding::new(
                    EdgeInsets::all(16.0),
                    Column::new(children![
                        // Layout.
                        Row::new(children![
                            Expanded::new(Text::new("left").style(title)),
                            Spacer::new(),
                            Badge { count: self.count },
                        ])
                        .main_axis_alignment(MainAxisAlignment::Center)
                        .cross_axis_alignment(CrossAxisAlignment::Center),
                        SizedBox::new().height(8.0),
                        Stack::new(children![
                            ColoredBox::new(theme.color_scheme.surface, SizedBox::new().width(40.0).height(40.0)),
                            Positioned::new(Icon::new(Icons::HOME)).top(4.0).left(4.0),
                        ]),
                        Align::new(Alignment::TOP_LEFT, Text::new("aligned").style(subtitle)),
                        ConstrainedBox::new(BoxConstraints::loose(Size::new(200.0, 40.0)), Divider::new()),
                        // Pictures and drawing.
                        ClipRRect::new(Image::asset("assets/logo.png")).border_radius(BorderRadius::circular(8.0)),
                        Opacity::new(0.35 + 0.65 * self.pulse.value(), Text::new("breathing")),
                        CustomPaint::new(|canvas: &mut Canvas, rect: Rect| {
                            canvas.draw_rect(rect, Colors::AMBER);
                            canvas.draw_circle(rect.center(), 8.0, Colors::WHITE);
                        })
                        .size(Size::new(40.0, 40.0)),
                        // Input.
                        TextField::new()
                            .controller(self.field.clone())
                            .obscure_text(false)
                            .on_changed(typed)
                            .decoration(InputDecoration::new().label_text("Name").hint_text("Ada")),
                        ListTile::new()
                            .leading(CircleAvatar::new().child(Text::new("A")))
                            .title(Text::new(self.text.clone()))
                            .subtitle(Text::new("subtitle"))
                            .trailing(Switch::new(self.dark).on_changed(set_dark))
                            .on_tap(to_end),
                        Checkbox::new(self.big)
                            .on_changed(context.set_state_with(|state: &mut TourPageState, on| state.big = on)),
                        GestureDetector::new(Text::new("tap me"))
                            .on_tap(|| ())
                            .on_tap_down(|| ())
                            .on_tap_up(|| ())
                            .on_tap_cancel(|| ())
                            .behavior(HitTestBehavior::Opaque),
                        MouseRegion::new(Text::new("hover")).cursor(SystemMouseCursors::CLICK),
                        IgnorePointer::new(Text::new("not tappable")),
                        // Buttons.
                        Row::new(children![
                            ElevatedButton::new(Text::new("Elevated")).on_pressed(bump.clone()),
                            FilledButton::new(Text::new("Filled")).on_pressed(bump.clone()),
                            OutlinedButton::new(Text::new("Outlined")).on_pressed(bump.clone()),
                            TextButton::new(Text::new("Text")).on_pressed(bump.clone()),
                            IconButton::new(Icon::new(Icons::SETTINGS)).on_pressed(move || {
                                navigator.push(MaterialPageRoute::new(|_context| Badge { count: 7 }));
                            }),
                        ]),
                        // Progress, cards, tooltips.
                        Card::new(Tooltip::new("busy", CircularProgressIndicator::new())),
                        LinearProgressIndicator::new(),
                        // Animation, implicitly.
                        AnimatedContainer::new()
                            .duration(Duration::from_millis(300))
                            .curve(Curves::EASE_IN_OUT)
                            .width(if self.big { 220.0 } else { 120.0 })
                            .height(60.0)
                            .color(theme.color_scheme.primary),
                        AnimatedOpacity::new(if self.big { 1.0 } else { 0.2 }, Text::new("fading"))
                            .duration(Duration::from_millis(200)),
                        // Async.
                        FutureBuilder::new(self.users.clone(), |_context, snapshot| {
                            if snapshot.connection_state == ConnectionState::Waiting {
                                return CircularProgressIndicator::new().into_widget();
                            }
                            match &snapshot.data {
                                Some(Ok(users)) => {
                                    Text::new(format!("{} users", users.as_array().map_or(0, |a| a.len())))
                                        .into_widget()
                                }
                                Some(Err(problem)) => Text::new(problem.clone()).into_widget(),
                                None => SizedBox::new().into_widget(),
                            }
                        }),
                    ])
                    .main_axis_size(MainAxisSize::Min),
                ),
            )))
            .floating_action_button(FloatingActionButton::new(Icon::new(Icons::ADD)).tooltip("More").on_pressed(bump))
            .into_widget()
    }
}
