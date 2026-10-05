//! The part of the publishing page that signs in and opens the pull request.
//!
//! Everything else on that page is prose, so it is a plain function. This is
//! the one piece with state: who is signed in, the code GitHub gave them, the
//! entry they pasted, and what came back.
//!
//! The transport is in [`super::github`]; this is only the shape of it.

use shadcn_ui::*;

use super::github::{self, Device, Session, Submission};

/// Signs in and submits. See the [module documentation](self).
pub struct SubmitCard;

pub struct SubmitState {
    /// Whether a sign-in is under way. The flow reports through callbacks, so
    /// there is no handle to hold — a spawned future lives on the runtime.
    signing_in: bool,
    /// The code to type into github.com, once GitHub has given us one.
    device: Option<Device>,
    /// Why the sign-in did not work.
    sign_in_error: Option<String>,
    /// Who is signed in.
    session: Option<Session>,
    /// The entry being submitted — what `crust pkg publish` printed.
    entry: TextEditingController,
    /// The submission, once started.
    submitting: Option<Task<Result<Submission, String>>>,
    /// A complaint about the pasted entry, which is worth catching here rather
    /// than four API calls later.
    problem: Option<String>,
}

impl StatefulWidget for SubmitCard {
    type State = SubmitState;
    fn create_state(&self) -> SubmitState {
        SubmitState {
            signing_in: false,
            device: None,
            sign_in_error: None,
            session: None,
            entry: TextEditingController::new(),
            submitting: None,
            problem: None,
        }
    }
}

impl State for SubmitState {
    type Widget = SubmitCard;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let theme = Theme::of(context);
        let body = match (&self.session, &self.submitting) {
            (Some(session), Some(task)) => self.in_flight(session, task.clone(), context, &theme),
            (Some(session), None) => self.form(session, context, &theme),
            (None, _) => self.sign_in(context, &theme),
        };

        Container::new()
            .padding(EdgeInsets::all(18.0))
            .decoration(
                BoxDecoration::new()
                    .color(theme.colors.card)
                    .border(Border::all(theme.colors.border, 1.0))
                    .border_radius(BorderRadius::circular(theme.radius.lg)),
            )
            .child(
                Column::new(body)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .main_axis_size(MainAxisSize::Min),
            )
            .into_widget()
    }
}

impl SubmitState {
    /// Before signing in: the button, and the code once there is one.
    fn sign_in(&self, context: &mut StateContext<'_, Self>, theme: &Theme) -> Vec<Widget> {
        let mut children = vec![
            heading("Submit it from here", theme),
            prose(
                "Or let this page do it. Signing in to GitHub lets it fork the index, commit your entry and \
                 open the pull request for you — the same thing crust pkg publish --submit does.",
                theme,
            ),
        ];

        // The code GitHub gave us, while we wait for it to be approved.
        if let Some(device) = &self.device {
            let uri = device.verification_uri.clone();
            children.push(SizedBox::new().height(14.0).into_widget());
            children.push(prose("Enter this code on GitHub:", theme));
            children.push(
                Container::new()
                    .padding(EdgeInsets::symmetric(14.0, 18.0))
                    .decoration(
                        BoxDecoration::new()
                            .color(theme.colors.muted)
                            .border_radius(BorderRadius::circular(theme.radius.lg)),
                    )
                    .child(
                        Text::new(device.user_code.clone())
                            .text_align(TextAlign::Center)
                            .style(
                                TextStyle::new()
                                    .font_family("JetBrains Mono")
                                    .font_size(26.0)
                                    .color(theme.colors.foreground)
                                    .height(1.3),
                            ),
                    )
                    .into_widget(),
            );
            children.push(SizedBox::new().height(12.0).into_widget());
            children.push(
                Row::new(children![
                    Button::new("Open GitHub").on_pressed(move || {
                        crust::services::launch_url(&uri);
                    }),
                    SizedBox::new().width(10.0),
                    Expanded::new(
                        Text::new("Waiting for you to approve it…").style(theme.muted()),
                    ),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .into_widget(),
            );
        }

        if let Some(problem) = &self.sign_in_error {
            children.push(SizedBox::new().height(14.0).into_widget());
            children.push(
                Alert::new().title("Could not sign in").description(problem.clone()).destructive().into_widget(),
            );
        }

        if !self.signing_in {
            let show_code = context.set_state_with(|s, device: Device| s.device = Some(device));
            let finished = context.set_state_with(|s, outcome: Result<Session, String>| {
                s.signing_in = false;
                s.device = None;
                match outcome {
                    Ok(session) => {
                        s.session = Some(session);
                        s.sign_in_error = None;
                    }
                    Err(problem) => s.sign_in_error = Some(problem),
                }
            });
            let start = context.set_state_with(move |s, _: ()| {
                s.signing_in = true;
                s.sign_in_error = None;
                let show_code = show_code.clone();
                let finished = finished.clone();
                github::sign_in(move |device| show_code(device), move |outcome| finished(outcome));
            });
            children.push(SizedBox::new().height(14.0).into_widget());
            children.push(
                Row::new(children![Button::new("Sign in with GitHub").on_pressed(move || start(()))])
                    .main_axis_size(MainAxisSize::Min)
                    .into_widget(),
            );
            children.push(SizedBox::new().height(10.0).into_widget());
            children.push(prose(
                "It asks for the public_repo scope — enough to fork the index and open a request, and nothing                  else. Nothing is stored: close the tab and the sign-in is gone.",
                theme,
            ));
        }
        children
    }

    /// Signed in: paste the entry and send it.
    fn form(&self, session: &Session, context: &mut StateContext<'_, Self>, theme: &Theme) -> Vec<Widget> {
        let mut children = vec![
            heading("Submit it from here", theme),
            Padding::new(
                EdgeInsets::only().bottom(12.0),
                Row::new(children![
                    Badge::new(format!("Signed in as {}", session.login)).secondary(),
                    SizedBox::new().width(10.0),
                    MouseRegion::new(
                        GestureDetector::new(Text::new("sign out").style(theme.muted().color(super::markdown::ACCENT)))
                            .on_tap({
                                let sign_out = context.set_state_with(|s, _: ()| {
                                    s.session = None;
                                    s.device = None;
                                    s.signing_in = false;
                                    s.sign_in_error = None;
                                    s.submitting = None;
                                });
                                move || sign_out(())
                            }),
                    )
                    .cursor(MouseCursor::Click),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Center),
            )
            .into_widget(),
            prose("Paste what crust pkg publish printed:", theme),
            Textarea::new()
                .controller(self.entry.clone())
                .rows(9)
                .max_rows(20)
                .placeholder("name: crust_charts")
                .style(TextStyle::new().font_family("JetBrains Mono").font_size(13.0))
                .into_widget(),
        ];

        if let Some(problem) = &self.problem {
            children.push(SizedBox::new().height(12.0).into_widget());
            children.push(
                Alert::new().title("That entry is not ready").description(problem.clone()).destructive().into_widget(),
            );
        }

        let entry = self.entry.clone();
        let session = session.clone();
        let send = context.set_state_with(move |s, _: ()| {
            let text = s.entry.text();
            match github::describe(&text) {
                Ok((name, version)) => {
                    s.problem = None;
                    s.submitting = Some(github::submit(session.clone(), name, version, text));
                }
                Err(problem) => s.problem = Some(problem),
            }
        });
        let _ = entry;

        children.push(SizedBox::new().height(14.0).into_widget());
        children.push(
            Row::new(children![Button::new("Open the pull request").on_pressed(move || send(()))])
                .main_axis_size(MainAxisSize::Min)
                .into_widget(),
        );
        children.push(SizedBox::new().height(10.0).into_widget());
        children.push(prose(
            "Make sure the tag the entry names is pushed first — the index checks out that tag, so an entry \
             without one is an entry nobody can install.",
            theme,
        ));
        children
    }

    /// While the submission is in flight, and after.
    fn in_flight(
        &self,
        session: &Session,
        task: Task<Result<Submission, String>>,
        context: &mut StateContext<'_, Self>,
        theme: &Theme,
    ) -> Vec<Widget> {
        let again = context.set_state_with(|s, _: ()| {
            s.submitting = None;
            s.problem = None;
        });
        let login = session.login.clone();
        vec![
            heading("Submit it from here", theme),
            Padding::new(
                EdgeInsets::only().bottom(12.0),
                Badge::new(format!("Signed in as {login}")).secondary(),
            )
            .into_widget(),
            FutureBuilder::new(task, {
                let theme = theme.clone();
                move |_cx, snapshot| {
                    if snapshot.connection_state == ConnectionState::Waiting {
                        return Text::new("Forking the index, committing the entry, opening the request…")
                            .style(theme.muted())
                            .into_widget();
                    }
                    match &snapshot.data {
                        Some(Ok(submission)) => {
                            let url = submission.url.clone();
                            let opened = url.clone();
                            Column::new(children![
                                Alert::new()
                                    .title(if submission.update {
                                        "The entry is updated"
                                    } else {
                                        "The pull request is open"
                                    })
                                    .description(
                                        "It is reviewed by hand, so it is listed once that is merged. Nothing \
                                         was uploaded: the store keeps the entry, your repository keeps the code."
                                            .to_string(),
                                    ),
                                SizedBox::new().height(12.0),
                                Row::new(children![
                                    Button::new("See the pull request").on_pressed(move || {
                                        crust::services::launch_url(&opened);
                                    }),
                                    SizedBox::new().width(10.0),
                                    Button::new("Submit another").outline().on_pressed({
                                        let again = again.clone();
                                        move || again(())
                                    }),
                                ])
                                .main_axis_size(MainAxisSize::Min),
                            ])
                            .cross_axis_alignment(CrossAxisAlignment::Stretch)
                            .main_axis_size(MainAxisSize::Min)
                            .into_widget()
                        }
                        Some(Err(problem)) => Column::new(children![
                            Alert::new()
                                .title("That did not go through")
                                .description(problem.clone())
                                .destructive(),
                            SizedBox::new().height(12.0),
                            Row::new(children![Button::new("Try again").outline().on_pressed({
                                let again = again.clone();
                                move || again(())
                            })])
                            .main_axis_size(MainAxisSize::Min),
                        ])
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .main_axis_size(MainAxisSize::Min)
                        .into_widget(),
                        None => SizedBox::new().into_widget(),
                    }
                }
            })
            .into_widget(),
        ]
    }
}

fn heading(text: &str, theme: &Theme) -> Widget {
    Padding::new(
        EdgeInsets::only().bottom(8.0),
        Text::new(text.to_string()).style(
            theme
                .font(TextStyle::new())
                .font_size(17.0)
                .font_weight(FontWeight::W600)
                .color(theme.colors.foreground)
                .height(1.3),
        ),
    )
    .into_widget()
}

fn prose(text: &str, theme: &Theme) -> Widget {
    Text::new(text.to_string()).style(theme.muted().height(1.55)).into_widget()
}
