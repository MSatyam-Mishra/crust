//! The page that answers "how do I publish mine?".
//!
//! There is no upload button here, and that is the design rather than a gap:
//! the index holds no code, so publishing is a tag in your own repository and
//! one small file in this one. What this page has to do is make that obvious
//! and make the last step one click — the button opens GitHub's new-file form
//! with the entry already filled in.

use shadcn_ui::*;

use super::markdown::{self, ACCENT};

/// Where the index lives, and where a new entry goes.
pub const REPOSITORY: &str = "https://github.com/MSatyam-Mishra/crust";
pub const PUBLISHING_GUIDE: &str =
    "https://github.com/MSatyam-Mishra/crust/blob/master/crustpack.store/PUBLISHING.md";

/// The entry a new package adds, which is also what `crust pkg publish`
/// prints after it has checked everything.
const EXAMPLE_ENTRY: &str = "name: crust_charts\ndescription: \"Charts for Crust: line, bar and pie, drawn by the engine.\"\nrepository: https://github.com/someone/crust_charts\nlicense: MIT OR Apache-2.0\ntags: [charts, dataviz]\nversions:\n  - version: 0.2.1\n    tag: v0.2.1";

/// GitHub will open its new-file editor with the path and contents already
/// set, so the last step is a click and a commit message.
fn new_file_url() -> String {
    let value = urlencode(EXAMPLE_ENTRY);
    format!(
        "{REPOSITORY}/new/master?filename=crustpack.store/packages/your_package.yaml&value={value}"
    )
}

/// Percent-encoding for a query value. Only the unreserved characters go
/// through untouched, which is more than enough for YAML.
fn urlencode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*byte as char),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// One numbered step, with whatever it takes to do it underneath.
fn step(number: usize, title: &str, body: Vec<Widget>, theme: &Theme) -> Widget {
    let mut column: Vec<Widget> = vec![
        Text::new(title.to_string())
            .style(
                theme
                    .font(TextStyle::new())
                    .font_size(17.0)
                    .font_weight(FontWeight::W600)
                    .color(theme.colors.foreground)
                    .height(1.3),
            )
            .into_widget(),
        SizedBox::new().height(8.0).into_widget(),
    ];
    column.extend(body);

    Padding::new(
        EdgeInsets::only().bottom(28.0),
        Row::new(children![
            Container::new()
                .width(28.0)
                .height(28.0)
                .alignment(Alignment::CENTER)
                .decoration(
                    BoxDecoration::new().color(theme.colors.muted).border_radius(BorderRadius::circular(14.0))
                )
                .child(Text::new(number.to_string()).style(
                    theme.font(TextStyle::new()).font_size(13.0).font_weight(FontWeight::W600).color(theme.colors.muted_foreground).height(1.0)
                )),
            SizedBox::new().width(16.0),
            Expanded::new(
                Column::new(column).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min)
            ),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start),
    )
    .into_widget()
}

fn prose(text: &str, theme: &Theme) -> Widget {
    Padding::new(EdgeInsets::only().bottom(10.0), Text::new(text.to_string()).style(theme.muted().height(1.55)))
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

/// The whole page.
pub fn page(theme: &Theme, back: impl Fn(()) + 'static) -> Widget {
    let mut children: Vec<Widget> = vec![
        MouseRegion::new(
            GestureDetector::new(Text::new("← all packages").style(theme.muted().color(ACCENT)))
                .on_tap(move || back(())),
        )
        .cursor(MouseCursor::Click)
        .into_widget(),
        SizedBox::new().height(20.0).into_widget(),
        Text::new("Publish a package")
            .style(
                theme
                    .font(TextStyle::new())
                    .font_size(30.0)
                    .font_weight(FontWeight::W600)
                    .color(theme.colors.foreground)
                    .height(1.2),
            )
            .into_widget(),
        SizedBox::new().height(10.0).into_widget(),
        Text::new(
            "There is no upload here, and nothing to sign up for. Your package stays in your own \
             repository; this index only records where it is. Publishing is a tag and one small file.",
        )
        .style(theme.muted().font_size(17.0).height(1.55))
        .into_widget(),
        SizedBox::new().height(32.0).into_widget(),
        step(
            1,
            "Fill in crust.yaml",
            vec![
                prose("The index asks for four things beyond the usual.", theme),
                shell(
                    "name: crust_charts\ndescription: \"Charts for Crust: line, bar and pie.\"\nversion: 0.2.1\n\nrepository: https://github.com/someone/crust_charts\nlicense: MIT OR Apache-2.0\ntopics: [charts, dataviz]",
                    theme,
                ),
            ],
            theme,
        ),
        step(
            2,
            "Run crust pkg publish",
            vec![
                prose(
                    "It checks everything the index will check, writes the Cargo.toml your package has to \
                     commit, and prints the entry to submit.",
                    theme,
                ),
                shell("cd crust_charts\ncrust pkg publish", theme),
                SizedBox::new().height(10.0).into_widget(),
                Alert::new()
                    .title("It commits a Cargo.toml — on purpose")
                    .description(
                        "Normally that file is generated and ignored, because it holds a path to the SDK on \
                         your machine. Cargo cannot build from git without one, so a published package commits \
                         a portable version that names the framework by git tag instead.",
                    )
                    .into_widget(),
            ],
            theme,
        ),
        step(
            3,
            "Tag the release",
            vec![
                prose("The tag is what Cargo checks out, so it has to exist before anyone can install it.", theme),
                shell("git add Cargo.toml\ngit commit -m \"Release 0.2.1\"\ngit tag v0.2.1\ngit push && git push --tags", theme),
            ],
            theme,
        ),
        step(
            4,
            "Open a pull request",
            vec![
                prose(
                    "Add what crust pkg publish printed as packages/<your_package>.yaml. The button below opens \
                     GitHub's new-file form with an example already in it — replace it with yours.",
                    theme,
                ),
                shell(EXAMPLE_ENTRY, theme),
                SizedBox::new().height(14.0).into_widget(),
                Row::new(children![
                    Button::new("Start the pull request").on_pressed(|| {
                        crust::services::launch_url(&new_file_url());
                    }),
                    SizedBox::new().width(10.0),
                    Button::new("Read the full guide").outline().on_pressed(|| {
                        crust::services::launch_url(PUBLISHING_GUIDE);
                    }),
                ])
                .main_axis_size(MainAxisSize::Min)
                .into_widget(),
                SizedBox::new().height(18.0).into_widget(),
                super::submit::SubmitCard.into_widget(),
            ],
            theme,
        ),
        Separator::new().into_widget(),
        SizedBox::new().height(20.0).into_widget(),
        Text::new("What gets checked")
            .style(
                theme
                    .font(TextStyle::new())
                    .font_size(20.0)
                    .font_weight(FontWeight::W600)
                    .color(theme.colors.foreground)
                    .height(1.3),
            )
            .into_widget(),
        SizedBox::new().height(10.0).into_widget(),
    ];

    // The rules, as prose — the same renderer a README goes through.
    children.extend(markdown::render(
                "Automatically, on every pull request: the file is named after the package and the name is a valid \
                 one; the description is one line of 10 to 200 characters; the repository is a GitHub, GitLab or \
                 Codeberg URL; there is a licence and at least one version; every version has a tag; and no version \
                 is listed twice.\n\nBy a person, before merging: that the repository is what the entry says it is, \
                 that the package builds, and that it is a Crust package rather than something that wandered in.\n\n\
                 Names are first come, first served. `crust`, `crust_cli` and `crust_macros` are reserved.",
        theme,
    ));

    Column::new(children)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
}
