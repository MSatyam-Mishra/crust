//! Markdown, rendered as widgets rather than as HTML.
//!
//! A README is other people's text, and here it becomes a tree of `Text`,
//! `Container` and `Table` like anything else on the page — there is no HTML
//! anywhere in this site, so there is nothing for a README to inject into.
//! The worst a hostile one can do is look odd.
//!
//! Inline styling is what makes [`Wrap`] necessary: a paragraph with a bold
//! word in it is several `Text` widgets that have to flow onto as many lines
//! as they need, which is exactly what `Wrap` does and what a `Row` cannot.

use shadcn_ui::*;

/// One run of text inside a paragraph, and how it is set.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// Where the link goes, for the spans that are one.
    pub link: Option<String>,
}

impl Span {
    fn plain(text: &str) -> Span {
        Span { text: text.to_string(), bold: false, italic: false, code: false, link: None }
    }

    /// Whether this run is a link that can be opened.
    pub fn is_link(&self) -> bool {
        self.link.is_some()
    }
}

/// Splits a line into runs: `**bold**`, `*thin*`, `` `code` `` and `[text](url)`.
///
/// Anything it does not recognise stays as it was written, which is what a
/// reader expects of a stray asterisk.
pub fn spans(line: &str) -> Vec<Span> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<Span> = Vec::new();
    let mut plain = String::new();
    let mut i = 0;

    let push = |out: &mut Vec<Span>, plain: &mut String| {
        if !plain.is_empty() {
            out.push(Span::plain(plain));
            plain.clear();
        }
    };

    while i < chars.len() {
        // Code first: nothing inside backticks means anything else.
        if chars[i] == '`' {
            if let Some(end) = find(&chars, i + 1, '`') {
                push(&mut out, &mut plain);
                out.push(Span {
                    text: chars[i + 1..end].iter().collect(),
                    bold: false,
                    italic: false,
                    code: true,
                    link: None,
                });
                i = end + 1;
                continue;
            }
        }
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            if let Some(end) = find_pair(&chars, i + 2) {
                push(&mut out, &mut plain);
                out.push(Span {
                    text: chars[i + 2..end].iter().collect(),
                    bold: true,
                    italic: false,
                    code: false,
                    link: None,
                });
                i = end + 2;
                continue;
            }
        }
        if chars[i] == '*' {
            if let Some(end) = find(&chars, i + 1, '*') {
                push(&mut out, &mut plain);
                out.push(Span {
                    text: chars[i + 1..end].iter().collect(),
                    bold: false,
                    italic: true,
                    code: false,
                    link: None,
                });
                i = end + 1;
                continue;
            }
        }
        // `[label](url)` and `![alt](url)`: the label is what is shown, and
        // an image becomes its alt text, since there is nothing to load.
        if chars[i] == '[' || (chars[i] == '!' && chars.get(i + 1) == Some(&'[')) {
            let open = if chars[i] == '!' { i + 1 } else { i };
            if let Some(close) = find(&chars, open + 1, ']') {
                if chars.get(close + 1) == Some(&'(') {
                    if let Some(end) = find(&chars, close + 2, ')') {
                        push(&mut out, &mut plain);
                        let label: String = chars[open + 1..close].iter().collect();
                        let url: String = chars[close + 2..end].iter().collect();
                        if chars[i] == '!' {
                            if !label.is_empty() {
                                out.push(Span::plain(&format!("[{label}]")));
                            }
                        } else {
                            out.push(Span {
                                text: label,
                                bold: false,
                                italic: false,
                                code: false,
                                // The URL as written; whether it can be opened
                                // is decided when it is clicked.
                                link: Some(url.split_whitespace().next().unwrap_or("").to_string()),
                            });
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        plain.push(chars[i]);
        i += 1;
    }
    push(&mut out, &mut plain);
    out
}

fn find(chars: &[char], from: usize, what: char) -> Option<usize> {
    (from..chars.len()).find(|&i| chars[i] == what)
}

fn find_pair(chars: &[char], from: usize) -> Option<usize> {
    (from..chars.len().saturating_sub(1)).find(|&i| chars[i] == '*' && chars[i + 1] == '*')
}

/// One piece of a README, ready to be turned into widgets.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(usize, String),
    Paragraph(String),
    Code(String),
    Bullets(Vec<String>),
    Numbers(Vec<String>),
    Quote(Vec<String>),
    Table(Vec<String>, Vec<Vec<String>>),
    Rule,
}

/// Splits a README into blocks. Everything this does not know about becomes a
/// paragraph, so nothing is ever dropped.
pub fn blocks(source: &str) -> Vec<Block> {
    let lines: Vec<&str> = source.replace("\r\n", "\n").lines().map(|l| l.to_string()).collect::<Vec<_>>().leak().iter().map(|s| s.as_str()).collect();
    let mut out = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() {
            i += 1;
            continue;
        }

        // Fenced code, kept exactly as written.
        let fence = line.trim_start();
        if fence.starts_with("```") || fence.starts_with("~~~") {
            let marker = &fence[..3];
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with(marker) {
                body.push(lines[i]);
                i += 1;
            }
            i += 1;
            out.push(Block::Code(body.join("\n")));
            continue;
        }

        if let Some(rest) = heading(line) {
            out.push(Block::Heading(rest.0, rest.1));
            i += 1;
            continue;
        }

        let trimmed = line.trim();
        if trimmed.len() >= 3 && (trimmed.chars().all(|c| c == '-') || trimmed.chars().all(|c| c == '*')) {
            out.push(Block::Rule);
            i += 1;
            continue;
        }

        // A table: a header row, a row of dashes, then the body.
        if is_row(line) && i + 1 < lines.len() && is_divider(lines[i + 1]) {
            let head = cells(line);
            i += 2;
            let mut body = Vec::new();
            while i < lines.len() && is_row(lines[i]) {
                body.push(cells(lines[i]));
                i += 1;
            }
            out.push(Block::Table(head, body));
            continue;
        }

        if let Some(first) = bullet(line) {
            let ordered = first.0;
            let mut items = vec![first.1];
            i += 1;
            while i < lines.len() {
                match bullet(lines[i]) {
                    Some((same, item)) if same == ordered => {
                        items.push(item);
                        i += 1;
                    }
                    // An indented continuation belongs to the item above it.
                    _ if !lines[i].trim().is_empty() && lines[i].starts_with(' ') => {
                        if let Some(last) = items.last_mut() {
                            last.push(' ');
                            last.push_str(lines[i].trim());
                        }
                        i += 1;
                    }
                    _ => break,
                }
            }
            out.push(if ordered { Block::Numbers(items) } else { Block::Bullets(items) });
            continue;
        }

        if line.trim_start().starts_with('>') {
            let mut quoted = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('>') {
                quoted.push(lines[i].trim_start().trim_start_matches('>').trim().to_string());
                i += 1;
            }
            out.push(Block::Quote(quoted));
            continue;
        }

        // A paragraph runs until a blank line or something that starts a block.
        let mut paragraph = Vec::new();
        while i < lines.len() && !starts_a_block(lines[i]) {
            paragraph.push(lines[i].trim());
            i += 1;
        }
        if !paragraph.is_empty() {
            out.push(Block::Paragraph(paragraph.join(" ")));
        } else {
            i += 1;
        }
    }
    out
}

fn heading(line: &str) -> Option<(usize, String)> {
    let trimmed = line.trim_start();
    let level = trimmed.chars().take_while(|c| *c == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = trimmed[level..].trim();
    if rest.is_empty() && level > 0 {
        return None;
    }
    if !trimmed[level..].starts_with(' ') {
        return None;
    }
    Some((level, rest.trim_end_matches('#').trim().to_string()))
}

fn bullet(line: &str) -> Option<(bool, String)> {
    let trimmed = line.trim_start();
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(marker) {
            return Some((false, rest.trim().to_string()));
        }
    }
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && trimmed[digits..].starts_with(". ") {
        return Some((true, trimmed[digits + 2..].trim().to_string()));
    }
    None
}

fn is_row(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.len() > 1
}

fn is_divider(line: &str) -> bool {
    is_row(line) && line.trim().trim_matches('|').chars().all(|c| c == '-' || c == ':' || c == ' ' || c == '|')
}

fn cells(line: &str) -> Vec<String> {
    line.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(|c| c.trim().to_string()).collect()
}

fn starts_a_block(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.is_empty()
        || heading(line).is_some()
        || trimmed.starts_with("```")
        || trimmed.starts_with("~~~")
        || trimmed.starts_with('>')
        || bullet(line).is_some()
        || is_row(line)
}

// ---------------------------------------------------------------------------
// Blocks into widgets
// ---------------------------------------------------------------------------

/// The sizes a README is set in, taken from the theme so the page and the
/// components around it agree.
fn body(theme: &Theme) -> TextStyle {
    theme.body().height(1.6)
}

fn mono(theme: &Theme) -> TextStyle {
    TextStyle::new().font_family("JetBrains Mono").font_size(13.0).color(theme.colors.foreground).height(1.55)
}

/// A paragraph: one `Text` per word, so the line can break anywhere and each
/// word can be set differently from the one beside it.
fn paragraph(text: &str, theme: &Theme, base: TextStyle) -> Widget {
    let mut words: Vec<Widget> = Vec::new();
    for span in spans(text) {
        let style = if span.code {
            mono(theme).color(theme.colors.foreground)
        } else {
            let mut style = base;
            if span.bold {
                style = style.font_weight(FontWeight::W600);
            }
            if span.italic {
                style = style.font_style(FontStyle::Italic);
            }
            if span.is_link() {
                style = style.color(ACCENT).decoration(TextDecoration::UNDERLINE);
            }
            style
        };
        for word in span.text.split_whitespace() {
            if span.code {
                // Inline code keeps its tint, so it reads as code even when
                // it is one word in the middle of a sentence.
                words.push(
                    Container::new()
                        .padding(EdgeInsets::symmetric(1.0, 5.0))
                        .decoration(
                            BoxDecoration::new()
                                .color(theme.colors.muted)
                                .border_radius(BorderRadius::circular(5.0)),
                        )
                        .child(Text::new(word).style(style))
                        .into_widget(),
                );
            } else if let Some(url) = &span.link {
                words.push(link(word, url, style));
            } else {
                words.push(Text::new(word).style(style).into_widget());
            }
        }
    }
    // The gap between words is the font's own space, so a paragraph built out
    // of separate widgets reads as one sentence rather than a spaced-out list.
    Wrap::new(words).spacing(crust::text::measure_text(" ", &base)).run_spacing(2.0).into_widget()
}

/// Crust's orange, which this site uses for links and accents.
pub const ACCENT: Color = Color(0xFFEA580C);

/// A word that opens a link when it is clicked. Refused schemes simply do
/// nothing — `launch_url` decides, not the README.
pub fn link(word: &str, url: &str, style: TextStyle) -> Widget {
    let url = url.to_string();
    MouseRegion::new(
        GestureDetector::new(Text::new(word.to_string()).style(style))
            .on_tap(move || {
                crust::services::launch_url(&url);
            }),
    )
    .cursor(MouseCursor::Click)
    .into_widget()
}

/// Registers the fonts this app bundles.
///
/// `#[crust::main]` does this from `crust.yaml` when the app starts, which a
/// widget test never runs — so a test that wants to see what ships calls this
/// first. Loading a family twice is harmless.
pub fn load_fonts() {
    FontLoader::new("Inter")
        .add_font(include_bytes!("../assets/fonts/Inter-Regular.ttf").to_vec())
        .add_face(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").to_vec(), 600, false)
        .load();
    FontLoader::new("JetBrains Mono")
        .add_font(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").to_vec())
        .load();
}

/// Turns a README into the widgets that show it.
pub fn render(source: &str, theme: &Theme) -> Vec<Widget> {
    let mut out: Vec<Widget> = Vec::new();
    for block in blocks(source) {
        match block {
            Block::Heading(level, text) => {
                let size = match level {
                    1 => 25.0,
                    2 => 20.0,
                    3 => 17.0,
                    _ => 15.0,
                };
                out.push(SizedBox::new().height(if out.is_empty() { 0.0 } else { 18.0 }).into_widget());
                out.push(
                    Text::new(text)
                        .style(
                            TextStyle::new()
                                .font_size(size)
                                .font_weight(FontWeight::W600)
                                .color(theme.colors.foreground)
                                .height(1.3),
                        )
                        .into_widget(),
                );
                if level <= 2 {
                    out.push(SizedBox::new().height(8.0).into_widget());
                    out.push(Separator::new().into_widget());
                }
                out.push(SizedBox::new().height(8.0).into_widget());
            }
            Block::Paragraph(text) => {
                out.push(paragraph(&text, theme, body(theme)));
                out.push(SizedBox::new().height(12.0).into_widget());
            }
            Block::Code(text) => {
                let lines: Vec<Widget> = text
                    .lines()
                    .map(|line| Text::new(line.to_string()).style(mono(theme)).into_widget())
                    .collect();
                out.push(
                    Container::new()
                        .padding(EdgeInsets::all(14.0))
                        .decoration(
                            BoxDecoration::new()
                                .color(theme.colors.muted)
                                .border(Border::all(theme.colors.border, 1.0))
                                .border_radius(BorderRadius::circular(theme.radius.lg)),
                        )
                        .child(
                            Column::new(lines)
                                .cross_axis_alignment(CrossAxisAlignment::Start)
                                .main_axis_size(MainAxisSize::Min),
                        )
                        .into_widget(),
                );
                out.push(SizedBox::new().height(14.0).into_widget());
            }
            Block::Bullets(items) => {
                out.push(list(&items, theme, None));
                out.push(SizedBox::new().height(12.0).into_widget());
            }
            Block::Numbers(items) => {
                out.push(list(&items, theme, Some(())));
                out.push(SizedBox::new().height(12.0).into_widget());
            }
            Block::Quote(lines) => {
                out.push(
                    Container::new()
                        .padding(EdgeInsets::only().left(14.0).top(2.0).bottom(2.0))
                        .decoration(BoxDecoration::new().color(theme.colors.muted))
                        .child(paragraph(&lines.join(" "), theme, body(theme).color(theme.colors.muted_foreground)))
                        .into_widget(),
                );
                out.push(SizedBox::new().height(12.0).into_widget());
            }
            Block::Table(head, rows) => {
                out.push(
                    Table::new()
                        .no_hover()
                        .header(TableRow::new(head.iter().map(|c| TableHead::new(c.clone()).into_widget()).collect()))
                        .rows(
                            rows.iter()
                                .map(|row| {
                                    TableRow::new(
                                        row.iter()
                                            .map(|cell| {
                                                TableCell::with(paragraph(cell, theme, theme.body())).into_widget()
                                            })
                                            .collect(),
                                    )
                                })
                                .collect(),
                        )
                        .into_widget(),
                );
                out.push(SizedBox::new().height(14.0).into_widget());
            }
            Block::Rule => {
                out.push(SizedBox::new().height(8.0).into_widget());
                out.push(Separator::new().into_widget());
                out.push(SizedBox::new().height(14.0).into_widget());
            }
        }
    }
    out
}

fn list(items: &[String], theme: &Theme, ordered: Option<()>) -> Widget {
    let rows: Vec<Widget> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let marker = match ordered {
                Some(()) => format!("{}.", index + 1),
                None => "•".to_string(),
            };
            Padding::new(
                EdgeInsets::only().bottom(4.0),
                Row::new(children![
                    SizedBox::new().width(22.0).child(
                        Text::new(marker).style(body(theme).color(theme.colors.muted_foreground))
                    ),
                    Expanded::new(paragraph(item, theme, body(theme))),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start),
            )
            .into_widget()
        })
        .collect();
    Column::new(rows).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget()
}
