//! crustpack.store, built with Crust.
//!
//! The package index for Crust is a Crust app: the same widgets, the same
//! shadcn_ui components and the same renderer an app on a phone uses, compiled
//! to WebAssembly and drawing into a canvas. There is no HTML in this site
//! beyond the page that starts it.
//!
//!     cd crustpack.store/app
//!     crust run -d chrome          # or just `crust run` for a window
//!
//! It reads `index.json` from beside itself and each README from the
//! repository that owns it.

pub mod github;
pub mod index;
pub mod markdown;
pub mod publish;
pub mod submit;

use index::{Index, Package};
use shadcn_ui::*;

/// The widest the page's content gets, and the gutter either side of it.
///
/// The header and the body both measure themselves against this, so the logo
/// and the first line of the page start at the same x. They did not once, and
/// a column of text floating in the middle of a full-width header is the kind
/// of thing you cannot stop seeing.
pub const PAGE_WIDTH: f32 = 1080.0;
const GUTTER: f32 = 20.0;

/// Centres `child` in a column no wider than [`PAGE_WIDTH`], with the gutter
/// inside it so the edges line up whatever the window is doing.
pub fn page_shell<M: 'static>(child: impl IntoWidget<M>) -> Widget {
    Center::new(ConstrainedBox::new(
        BoxConstraints::new(0.0, PAGE_WIDTH + GUTTER * 2.0, 0.0, f32::INFINITY),
        Padding::new(EdgeInsets::symmetric(0.0, GUTTER), child),
    ))
    .into_widget()
}

#[crust::main]
fn main() {
    run_app(Store);
}

pub struct Store;

pub struct StoreState {
    /// The index, in flight or in hand.
    index: Task<Result<Index, String>>,
    /// The package being read, by name, and its README once it arrives.
    open: Option<String>,
    /// Whether the publishing page is showing instead of a package.
    publishing: bool,
    readme: Option<Task<Result<String, String>>>,
    query: TextEditingController,
    dark: bool,
}

impl StatefulWidget for Store {
    type State = StoreState;
    fn create_state(&self) -> StoreState {
        StoreState {
            index: index::load(),
            open: None,
            publishing: false,
            readme: None,
            query: TextEditingController::new(),
            dark: false,
        }
    }
}

impl State for StoreState {
    type Widget = Store;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        // A browser lends a page no fonts, so the app names the one it
        // brought with it.
        let theme = if self.dark { Theme::dark() } else { Theme::light() }.with_font("Inter");
        Shadcn::new(
            theme,
            Column::new(children![
                self.header(context, &theme),
                Expanded::new(SingleChildScrollView::new(page_shell(Padding::new(
                    EdgeInsets::symmetric(32.0, 0.0),
                    self.body(context),
                )))),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Stretch),
        )
        .into_widget()
    }
}

impl StoreState {
    fn header(&self, context: &mut StateContext<'_, Self>, theme: &Theme) -> Widget {
        let home = context.set_state_with(|s, _: ()| {
            s.open = None;
            s.publishing = false;
            s.readme = None;
        });
        let publish = context.set_state_with(|s, _: ()| {
            s.publishing = true;
            s.open = None;
        });
        let brand = GestureDetector::new(
            Row::new(children![
                Container::new()
                    .width(28.0)
                    .height(28.0)
                    .alignment(Alignment::CENTER)
                    .decoration(
                        BoxDecoration::new()
                            .color(markdown::ACCENT)
                            .border_radius(BorderRadius::circular(7.0)),
                    )
                    .child(Text::new("C").style(
                        TextStyle::new().font_size(15.0).font_weight(FontWeight::W600).color(Colors::WHITE).height(1.0)
                    )),
                SizedBox::new().width(10.0),
                Text::new("crustpack").style(
                    TextStyle::new().font_size(15.0).font_weight(FontWeight::W600).color(theme.colors.foreground)
                ),
                Text::new(".store").style(theme.muted().font_size(15.0)),
            ])
            .main_axis_size(MainAxisSize::Min)
            .cross_axis_alignment(CrossAxisAlignment::Center),
        )
        .on_tap(move || home(()));

        Container::new()
            .padding(EdgeInsets::symmetric(12.0, 0.0))
            .decoration(BoxDecoration::new().color(theme.colors.background).border(Border::all(
                theme.colors.border,
                1.0,
            )))
            .child(page_shell(
                Row::new(children![
                    MouseRegion::new(brand).cursor(MouseCursor::Click),
                    Spacer::new(),
                    Button::new("Publish a package").ghost().small().on_pressed(move || publish(())),
                    SizedBox::new().width(16.0),
                    Switch::new(self.dark)
                        .label("Dark")
                        .on_changed(context.set_state_with(|s, on: bool| s.dark = on)),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Center),
            ))
            .into_widget()
    }

    fn body(&self, context: &mut StateContext<'_, Self>) -> Widget {
        FutureBuilder::new(self.index.clone(), {
            let open = self.open.clone();
            let publishing = self.publishing;
            let dark = self.dark;
            let query = self.query.clone();
            let readme = self.readme.clone();
            // Opening a package starts its README on the way. Asking for it
            // from inside `build` would be asking for a rebuild in the middle
            // of one, which never arrives.
            let show = context.set_state_with(|s, (name, url): (String, String)| {
                s.open = Some(name);
                s.readme = Some(index::readme(url));
            });
            let back = context.set_state_with(|s, _: ()| {
                s.open = None;
                s.readme = None;
            });
            let refine = context.set_state_with(|s, _: String| {
                // The controller already holds the text; this only asks for a
                // rebuild so the list matches what was typed.
                let _ = &s.query;
            });
            move |_context, snapshot| {
                let theme = if dark { Theme::dark() } else { Theme::light() };
                if snapshot.connection_state == ConnectionState::Waiting {
                    return waiting("Reading the index…", &theme);
                }
                match &snapshot.data {
                    Some(Err(problem)) => Alert::new()
                        .title("The index could not be read")
                        .description(problem.clone())
                        .destructive()
                        .into_widget(),
                    Some(Ok(index)) if publishing => publish::page(&theme, back.clone()),
                    Some(Ok(index)) => match &open {
                        Some(name) => match index.packages.iter().find(|p| &p.name == name) {
                            Some(package) => package_page(package, readme.clone(), &theme, back.clone()),
                            None => Alert::new().title("No such package").into_widget(),
                        },
                        None => package_list(index, &query, &theme, show.clone(), refine.clone()),
                    },
                    None => waiting("Reading the index…", &theme),
                }
            }
        })
        .into_widget()
    }
}

pub fn waiting(what: &str, theme: &Theme) -> Widget {
    Padding::new(
        EdgeInsets::symmetric(40.0, 0.0),
        Column::new(children![
            Skeleton::new().height(18.0),
            SizedBox::new().height(10.0),
            Skeleton::new().height(14.0),
            SizedBox::new().height(20.0),
            Text::new(what.to_string()).style(theme.muted()),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min),
    )
    .into_widget()
}

pub fn package_list(
    index: &Index,
    query: &TextEditingController,
    theme: &Theme,
    show: impl Fn((String, String)) + Clone + 'static,
    refine: impl Fn(String) + 'static,
) -> Widget {
    let text = query.text();
    let hits: Vec<&Package> = index.packages.iter().filter(|p| p.matches(&text)).collect();
    let total = index.packages.len();

    let mut children: Vec<Widget> = vec![
        Text::new("Packages for Crust")
            .style(
                TextStyle::new()
                    .font_size(30.0)
                    .font_weight(FontWeight::W600)
                    .color(theme.colors.foreground)
                    .height(1.2),
            )
            .into_widget(),
        SizedBox::new().height(8.0).into_widget(),
        Text::new(format!(
            "{total} package{}, each living in its author's own repository. Add one by name:",
            if total == 1 { "" } else { "s" }
        ))
        .style(theme.muted())
        .into_widget(),
        SizedBox::new().height(12.0).into_widget(),
        shell("crust pkg add <name>", theme),
        SizedBox::new().height(24.0).into_widget(),
        Input::new().controller(query.clone()).placeholder("Search by name, tag or description").on_changed(refine).into_widget(),
        SizedBox::new().height(20.0).into_widget(),
    ];

    if hits.is_empty() {
        children.push(
            Alert::new()
                .title(if total == 0 { "No packages yet" } else { "Nothing matches" })
                .description(if total == 0 {
                    "Yours could be the first.".to_string()
                } else {
                    format!("Nothing matches “{text}”.")
                })
                .into_widget(),
        );
    }
    for package in hits {
        children.push(card(package, theme, show.clone()));
        children.push(SizedBox::new().height(12.0).into_widget());
    }

    Column::new(children).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget()
}

pub fn card(package: &Package, theme: &Theme, show: impl Fn((String, String)) + 'static) -> Widget {
    let name = package.name.clone();
    let readme_url = package.readme_url.clone();
    let mut title: Vec<Widget> = vec![
        Text::new(package.name.clone())
            .style(
                TextStyle::new()
                    .font_size(17.0)
                    .font_weight(FontWeight::W600)
                    .color(theme.colors.foreground)
                    .height(1.2),
            )
            .into_widget(),
        SizedBox::new().width(8.0).into_widget(),
        Text::new(package.latest.clone()).style(theme.muted().font_size(13.0)).into_widget(),
    ];
    if package.sdk {
        title.push(SizedBox::new().width(8.0).into_widget());
        title.push(Badge::new("ships with the SDK").secondary().into_widget());
    }

    let mut body: Vec<Widget> = vec![
        Wrap::new(title).spacing(0.0).run_spacing(4.0).into_widget(),
        SizedBox::new().height(6.0).into_widget(),
        Text::new(package.description.clone()).style(theme.muted()).into_widget(),
    ];
    if !package.tags.is_empty() {
        body.push(SizedBox::new().height(10.0).into_widget());
        body.push(
            Wrap::new(package.tags.iter().map(|t| Badge::new(t.clone()).outline().into_widget()).collect())
                .spacing(6.0)
                .run_spacing(6.0)
                .into_widget(),
        );
    }

    MouseRegion::new(
        GestureDetector::new(
            Container::new()
                .padding(EdgeInsets::all(16.0))
                .decoration(
                    BoxDecoration::new()
                        .color(theme.colors.card)
                        .border(Border::all(theme.colors.border, 1.0))
                        .border_radius(BorderRadius::circular(theme.radius.lg)),
                )
                .child(
                    Column::new(body)
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .main_axis_size(MainAxisSize::Min),
                ),
        )
        .behavior(HitTestBehavior::Opaque)
        .on_tap(move || show((name.clone(), readme_url.clone()))),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

pub fn package_page(
    package: &Package,
    readme: Option<Task<Result<String, String>>>,
    theme: &Theme,
    back: impl Fn(()) + 'static,
) -> Widget {
    let mut facts: Vec<Widget> = vec![fact("Repository", &package.repository, theme)];
    if let Some(homepage) = &package.homepage {
        facts.push(fact("Homepage", homepage, theme));
    }
    if let Some(license) = &package.license {
        facts.push(fact("Licence", license, theme));
    }
    let versions: Vec<String> = package.versions.iter().map(|r| r.version.clone()).collect();
    facts.push(fact("Versions", &versions.join(", "), theme));

    let mut children: Vec<Widget> = vec![
        MouseRegion::new(
            GestureDetector::new(
                Text::new("← all packages").style(theme.muted().color(markdown::ACCENT)),
            )
            .on_tap(move || back(())),
        )
        .cursor(MouseCursor::Click)
        .into_widget(),
        SizedBox::new().height(16.0).into_widget(),
        Wrap::new(children![
            Text::new(package.name.clone()).style(
                TextStyle::new()
                    .font_size(28.0)
                    .font_weight(FontWeight::W600)
                    .color(theme.colors.foreground)
                    .height(1.2)
            ),
            SizedBox::new().width(10.0),
            Text::new(package.latest.clone()).style(theme.muted().font_size(15.0)),
        ])
        .into_widget(),
        SizedBox::new().height(8.0).into_widget(),
        Text::new(package.description.clone()).style(theme.muted().font_size(17.0)).into_widget(),
        SizedBox::new().height(20.0).into_widget(),
        shell(&format!("crust pkg add {}", package.name), theme),
        SizedBox::new().height(6.0).into_widget(),
        Text::new("which puts this in your crust.yaml:").style(theme.muted().font_size(14.0)).into_widget(),
        SizedBox::new().height(8.0).into_widget(),
        shell(&package.manifest_entry(), theme),
        SizedBox::new().height(16.0).into_widget(),
    ];
    children.extend(facts);
    children.push(SizedBox::new().height(28.0).into_widget());
    children.push(Separator::new().into_widget());
    children.push(SizedBox::new().height(20.0).into_widget());

    let base = package.readme_base();
    children.push(
        FutureBuilder::new(readme, {
            let dark = theme.dark;
            let base = base.clone();
            move |_context, snapshot| {
                let theme = if dark { Theme::dark() } else { Theme::light() };
                if snapshot.connection_state == ConnectionState::Waiting {
                    return waiting("Reading the README…", &theme);
                }
                match &snapshot.data {
                    Some(Ok(text)) => Column::new(markdown::render(text, &theme))
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .main_axis_size(MainAxisSize::Min)
                        .into_widget(),
                    Some(Err(problem)) => Alert::new()
                        .title("The README could not be read")
                        .description(format!("{problem} — it should be at {base}"))
                        .into_widget(),
                    None => waiting("Reading the README…", &theme),
                }
            }
        })
        .into_widget(),
    );

    Column::new(children).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget()
}

pub fn fact(label: &str, value: &str, theme: &Theme) -> Widget {
    Padding::new(
        EdgeInsets::only().bottom(6.0),
        Row::new(children![
            SizedBox::new().width(120.0).child(Text::new(label.to_string()).style(theme.muted())),
            Expanded::new(Text::new(value.to_string()).style(theme.body())),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start),
    )
    .into_widget()
}

/// A block of shell or YAML, set the way a terminal sets it.
pub fn shell(text: &str, theme: &Theme) -> Widget {
    let lines: Vec<Widget> = text
        .lines()
        .map(|line| {
            Text::new(line.to_string())
                .style(
                    TextStyle::new()
                        .font_family("JetBrains Mono")
                        .font_size(13.0)
                        .color(theme.colors.foreground)
                        .height(1.55),
                )
                .into_widget()
        })
        .collect();
    Container::new()
        .padding(EdgeInsets::symmetric(12.0, 14.0))
        .decoration(
            BoxDecoration::new()
                .color(theme.colors.muted)
                .border(Border::all(theme.colors.border, 1.0))
                .border_radius(BorderRadius::circular(theme.radius.lg)),
        )
        .child(Column::new(lines).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min))
        .into_widget()
}
