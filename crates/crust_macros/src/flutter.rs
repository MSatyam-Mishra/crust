//! `flutter!` — translates Dart/Flutter-style widget code into Crust calls.
//!
//! ```text
//! Scaffold(                                    Scaffold::new()
//!   appBar: AppBar(title: Text("Hi")),    →      .app_bar(AppBar::new().title(Text::new("Hi")))
//!   body: Center(child: Text("$n")),             .body(Center::new(Text::new(format!("{}", n))))
//! )
//! ```
//!
//! Rules, in short:
//! * `Widget(positional, name: value)` → the Crust constructor (see [`spec`]) plus a
//!   builder call per named argument (`camelCase` → `snake_case`); `name: null` is skipped.
//! * `Type.member` → `Type::MEMBER` (`Colors.deepPurple` → `Colors::DEEP_PURPLE`);
//!   `Type.member(...)` → `Type::member(...)` (named constructors / static methods).
//! * `[a, b, if (c) d, for (x in xs) e, ...rest]` → a `Vec<Widget>`.
//! * `() { ... }`, `(a, b) => expr` → `move` closures; `context` inside a closure is a
//!   captured [`ContextHandle`], `setState(() { self.x++; })` mutates the state.
//! * `"Count: $n ${self.total}"` → `format!`. `widget.field` → the widget configuration.
//! * Plain integer arguments become floats (`height: 16` → `.height(16.0)`), except
//!   integer parameters such as `itemCount`, `maxLines`, `flex`.

use proc_macro2::{Delimiter, TokenStream};

use crate::common::*;

/// Named parameters that take integers (everything else numeric is `f32`, like Flutter's `double`).
const INT_PARAMS: &[&str] = &[
    "itemCount", "maxLines", "minLines", "flex", "index", "initialIndex", "currentIndex", "count", "divisions",
    "statusCode", "rowsPerPage", "sortColumnIndex", "imageQuality", "cacheWidth", "cacheHeight", "maxRedirects",
    "days", "hours", "minutes", "seconds", "milliseconds", "microseconds", "limit",
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Any,
    Float,
    Int,
}

/// How a Flutter constructor maps onto Crust: the Rust function to call and which
/// Flutter parameters become its positional arguments (in order, with defaults).
struct Spec {
    func: &'static str,
    params: &'static [(&'static str, Option<&'static str>, Kind)],
}

const fn s(func: &'static str, params: &'static [(&'static str, Option<&'static str>, Kind)]) -> Spec {
    Spec { func, params }
}

use Kind::{Any as A, Float as F, Int as I};

fn spec(ty: &str, member: Option<&str>) -> Option<Spec> {
    Some(match (ty, member) {
        // Basic widgets
        ("Text", None) => s("Text::new", &[("data", None, A)]),
        ("Icon", None) => s("Icon::new", &[("icon", None, A)]),
        ("Center", None) => s("Center::new", &[("child", None, A)]),
        ("Align", None) => s("Align::new", &[("alignment", Some("::crust::geometry::Alignment::CENTER"), A), ("child", None, A)]),
        ("Padding", None) => s("Padding::new", &[("padding", None, A), ("child", None, A)]),
        ("SizedBox", None) => s("SizedBox::new", &[]),
        ("SizedBox", Some("expand")) => s("SizedBox::expand", &[]),
        ("SizedBox", Some("shrink")) => s("SizedBox::shrink", &[]),
        ("SizedBox", Some("square")) => s("SizedBox::square", &[("dimension", None, F)]),
        ("Container", None) => s("Container::new", &[]),
        ("Column", None) => s("Column::new", &[("children", Some("::std::vec::Vec::new()"), A)]),
        ("Row", None) => s("Row::new", &[("children", Some("::std::vec::Vec::new()"), A)]),
        ("Flex", None) => s("Flex::new", &[("direction", None, A), ("children", Some("::std::vec::Vec::new()"), A)]),
        ("Expanded", None) => s("Expanded::new", &[("child", None, A)]),
        ("Flexible", None) => s("Flexible::new", &[("child", None, A)]),
        ("Spacer", None) => s("Spacer::new", &[]),
        ("Stack", None) => s("Stack::new", &[("children", Some("::std::vec::Vec::new()"), A)]),
        ("Positioned", None) => s("Positioned::new", &[("child", None, A)]),
        ("Positioned", Some("fill")) => s("Positioned::fill", &[("child", None, A)]),
        ("IndexedStack", None) => s("IndexedStack::new", &[("index", Some("0"), I), ("children", None, A)]),
        ("ListView", None) => s("ListView::new", &[("children", Some("::std::vec::Vec::new()"), A)]),
        ("SingleChildScrollView", None) => s("SingleChildScrollView::new", &[("child", None, A)]),
        ("GestureDetector", None) => s("GestureDetector::new", &[("child", None, A)]),
        ("MouseRegion", None) => s("MouseRegion::new", &[("child", None, A)]),
        ("InkWell", None) => s("InkWell::new", &[("child", None, A)]),
        ("Opacity", None) => s("Opacity::new", &[("opacity", None, F), ("child", None, A)]),
        ("ClipRect", None) => s("ClipRect::new", &[("child", None, A)]),
        ("ClipRRect", None) => s("ClipRRect::new", &[("child", None, A)]),
        ("IgnorePointer", None) => s("IgnorePointer::new", &[("child", None, A)]),
        ("DecoratedBox", None) => s("DecoratedBox::new", &[("decoration", None, A), ("child", None, A)]),
        ("ColoredBox", None) => s("ColoredBox::new", &[("color", None, A), ("child", None, A)]),
        ("ConstrainedBox", None) => s("ConstrainedBox::new", &[("constraints", None, A), ("child", None, A)]),
        ("DefaultTextStyle", None) => s("DefaultTextStyle::new", &[("style", None, A), ("child", None, A)]),
        ("Theme", None) => s("Theme::new", &[("data", None, A), ("child", None, A)]),
        ("IconTheme", None) => s("IconTheme::new", &[("data", None, A), ("child", None, A)]),
        ("Builder", None) => s("Builder::new", &[("builder", None, A)]),
        ("Image", Some("asset")) => s("Image::asset", &[("name", None, A)]),
        ("Image", Some("memory")) => s("Image::memory", &[("bytes", None, A)]),
        ("Tooltip", None) => s("Tooltip::new", &[("message", None, A), ("child", None, A)]),
        // Material
        ("MaterialApp", None) => s("MaterialApp::new", &[]),
        ("Scaffold", None) => s("Scaffold::new", &[]),
        ("AppBar", None) => s("AppBar::new", &[]),
        ("ElevatedButton", None) => s("ElevatedButton::new", &[("child", None, A)]),
        ("FilledButton", None) => s("FilledButton::new", &[("child", None, A)]),
        ("OutlinedButton", None) => s("OutlinedButton::new", &[("child", None, A)]),
        ("TextButton", None) => s("TextButton::new", &[("child", None, A)]),
        ("IconButton", None) => s("IconButton::new", &[("icon", None, A)]),
        ("FloatingActionButton", None) => s("FloatingActionButton::new", &[("child", None, A)]),
        ("Material", None) => s("Material::new", &[("child", None, A)]),
        ("Card", None) => s("Card::new", &[("child", None, A)]),
        ("ListTile", None) => s("ListTile::new", &[]),
        ("Divider", None) => s("Divider::new", &[]),
        ("CircleAvatar", None) => s("CircleAvatar::new", &[]),
        ("Checkbox", None) => s("Checkbox::new", &[("value", None, A)]),
        ("Switch", None) => s("Switch::new", &[("value", None, A)]),
        ("TextField", None) => s("TextField::new", &[]),
        ("InputDecoration", None) => s("InputDecoration::new", &[]),
        ("TextEditingController", None) => s("TextEditingController::with_text", &[("text", Some("\"\""), A)]),
        ("MaterialPageRoute", None) => s("MaterialPageRoute::new", &[("builder", None, A)]),
        ("ButtonStyle", None) => s("ButtonStyle::new", &[]),
        // Theming & painting
        ("ThemeData", None) => s("ThemeData::new", &[]),
        ("ThemeData", Some("light")) => s("ThemeData::light", &[]),
        ("ThemeData", Some("dark")) => s("ThemeData::dark", &[]),
        ("ColorScheme", Some("fromSeed")) => s(
            "ColorScheme::from_seed_with_brightness",
            &[("seedColor", None, A), ("brightness", Some("::crust::material::Brightness::LIGHT"), A)],
        ),
        ("TextStyle", None) => s("TextStyle::new", &[]),
        ("BoxDecoration", None) => s("BoxDecoration::new", &[]),
        ("Border", Some("all")) => s("Border::all", &[("color", Some("::crust::color::Colors::BLACK"), A), ("width", Some("1.0"), F)]),
        ("BorderSide", None) => s("BorderSide::new", &[("color", Some("::crust::color::Colors::BLACK"), A), ("width", Some("1.0"), F)]),
        ("BorderRadius", Some("circular")) => s("BorderRadius::circular", &[("radius", None, F)]),
        ("BoxShadow", None) => s("BoxShadow::new", &[("color", Some("::crust::color::Color(0x42000000)"), A), ("blurRadius", Some("4.0"), F)]),
        ("EdgeInsets", Some("all")) => s("EdgeInsets::all", &[("value", None, F)]),
        ("EdgeInsets", Some("symmetric")) => {
            s("EdgeInsets::symmetric", &[("vertical", Some("0.0"), F), ("horizontal", Some("0.0"), F)])
        }
        ("EdgeInsets", Some("only")) => s("EdgeInsets::only", &[]),
        ("EdgeInsets", Some("fromLTRB")) => {
            s("EdgeInsets::from_ltrb", &[("left", None, F), ("top", None, F), ("right", None, F), ("bottom", None, F)])
        }
        ("BoxConstraints", None) => s(
            "BoxConstraints::new",
            &[
                ("minWidth", Some("0.0"), F),
                ("maxWidth", Some("f32::INFINITY"), F),
                ("minHeight", Some("0.0"), F),
                ("maxHeight", Some("f32::INFINITY"), F),
            ],
        ),
        ("Size", None) => s("Size::new", &[("width", None, F), ("height", None, F)]),
        ("Size", Some("square")) => s("Size::square", &[("dimension", None, F)]),
        ("Offset", None) => s("Offset::new", &[("dx", None, F), ("dy", None, F)]),
        ("Alignment", None) => s("Alignment::new", &[("x", None, F), ("y", None, F)]),
        ("Color", Some("fromARGB")) => s("Color::from_argb", &[("a", None, I), ("r", None, I), ("g", None, I), ("b", None, I)]),
        ("Color", Some("fromRGBO")) => s("Color::from_rgbo", &[("r", None, I), ("g", None, I), ("b", None, I), ("opacity", None, F)]),
        // Static helpers
        ("Theme", Some("of")) => s("Theme::of", &[("context", None, A)]),
        ("MediaQuery", Some("of")) => s("MediaQuery::of", &[("context", None, A)]),
        ("MediaQuery", Some("sizeOf")) => s("MediaQuery::size_of", &[("context", None, A)]),
        ("Navigator", Some("of")) => s("Navigator::of", &[("context", None, A)]),
        ("Navigator", Some("push")) => s("Navigator::push", &[("context", None, A), ("route", None, A)]),
        ("Navigator", Some("pushNamed")) => s("Navigator::push_named", &[("context", None, A), ("routeName", None, A)]),
        ("Navigator", Some("pop")) => s("Navigator::pop", &[("context", None, A)]),
        ("Navigator", Some("canPop")) => s("Navigator::can_pop", &[("context", None, A)]),
        ("ValueKey", None) => s("ValueKey", &[("value", None, A)]),
        // Async and networking
        ("Duration", None) => s(
            "::crust::dsl::duration",
            &[
                ("days", Some("0"), I),
                ("hours", Some("0"), I),
                ("minutes", Some("0"), I),
                ("seconds", Some("0"), I),
                ("milliseconds", Some("0"), I),
                ("microseconds", Some("0"), I),
            ],
        ),
        ("Future", Some("delayed")) => s("::crust::delayed", &[("duration", None, A)]),
        ("Http", None) => s("::crust::http::Http::with_options", &[("options", Some("::crust::http::BaseOptions::new()"), A)]),
        ("BaseOptions", None) => s("::crust::http::BaseOptions::new", &[]),
        ("Options", None) => s("::crust::http::Options::new", &[]),
        ("Headers", None) => s("::crust::http::Headers::new", &[]),
        ("CancelToken", None) => s("::crust::http::CancelToken::new", &[]),
        ("FormData", None) => s("::crust::http::FormData::new", &[]),
        ("InterceptorsWrapper", None) => s("::crust::http::InterceptorsWrapper::new", &[]),
        ("LogInterceptor", None) => s("::crust::http::LogInterceptor::new", &[]),
        ("ImagePicker", None) => s("::crust::picker::ImagePicker::new", &[]),
        ("XFile", None) => s("::crust::picker::XFile::new", &[("path", None, A)]),
        ("File", None) => s("::std::path::PathBuf::from", &[("path", None, A)]),
        ("FutureBuilder", None) => s("FutureBuilder::new", &[("future", None, A), ("builder", None, A)]),
        // Images
        ("Image", Some("network")) => s("Image::network", &[("src", None, A)]),
        ("Image", Some("file")) => s("Image::file", &[("file", None, A)]),
        ("Image", None) => s("Image::new", &[("image", None, A)]),
        ("NetworkImage", None) => s("::crust::widgets::NetworkImage", &[("url", None, A)]),
        ("AssetImage", None) => s("::crust::widgets::AssetImage", &[("name", None, A)]),
        ("FileImage", None) => s("::crust::widgets::FileImage", &[("file", None, A)]),
        ("MemoryImage", None) => s("::crust::widgets::MemoryImage", &[("bytes", None, A)]),
        // Progress indicators
        ("CircularProgressIndicator", None) => s("CircularProgressIndicator::new", &[]),
        ("LinearProgressIndicator", None) => s("LinearProgressIndicator::new", &[]),
        // Tables
        ("Table", None) => s("Table::new", &[("children", Some("::std::vec::Vec::new()"), A)]),
        ("TableRow", None) => s("TableRow::new", &[("children", Some("::std::vec::Vec::new()"), A)]),
        ("TableCell", None) => s("TableCell::new", &[("child", None, A)]),
        ("TableBorder", Some("all")) => s(
            "TableBorder::all",
            &[("color", Some("::crust::color::Colors::BLACK"), A), ("width", Some("1.0"), F)],
        ),
        ("TableBorder", Some("symmetric")) => s(
            "TableBorder::symmetric",
            &[
                ("inside", Some("::crust::decoration::BorderSide::default()"), A),
                ("outside", Some("::crust::decoration::BorderSide::default()"), A),
            ],
        ),
        ("FixedColumnWidth", None) => s("FixedColumnWidth", &[("width", None, F)]),
        ("FlexColumnWidth", None) => s("FlexColumnWidth", &[("flex", Some("1.0"), F)]),
        ("FractionColumnWidth", None) => s("FractionColumnWidth", &[("fraction", None, F)]),
        ("IntrinsicColumnWidth", None) => s("IntrinsicColumnWidth", &[]),
        ("DataTable", None) => s(
            "DataTable::new",
            &[("columns", Some("::std::vec::Vec::new()"), A), ("rows", Some("::std::vec::Vec::new()"), A)],
        ),
        ("DataColumn", None) => s("DataColumn::new", &[("label", None, A)]),
        ("DataRow", None) => s("DataRow::new", &[("cells", Some("::std::vec::Vec::new()"), A)]),
        ("DataRow", Some("byIndex")) => s("DataRow::by_index", &[("index", Some("0"), I), ("cells", None, A)]),
        ("DataCell", None) => s("DataCell::new", &[("child", None, A)]),
        ("PaginatedDataTable", None) => s("PaginatedDataTable::new", &[("columns", None, A), ("source", None, A)]),
        ("Key", None) => s("Key::new", &[("value", None, A)]),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Translation context
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Cx {
    /// Inside a `move` closure: `context` refers to a captured `ContextHandle`.
    in_closure: bool,
    /// A closure parameter named `context` shadows the outer one.
    context_shadowed: bool,
    /// Inside `setState(() { ... })`: `self` is the mutable state.
    in_set_state: bool,
    /// `return x` should produce a `Widget` (top-level statements of the macro).
    return_widget: bool,
    /// Loop variables bound by reference (fields read from them are cloned).
    ref_vars: Vec<String>,
    /// Inside a Rust macro call like `format!(...)`: rewrite names but not strings.
    in_macro: bool,
    /// Inside an `async` callback: `await` may throw and is caught for the user.
    in_async: bool,
    /// The closure being translated is a `builder:`, so it returns a `Widget`.
    widget_closure: bool,
}

#[derive(Default)]
struct Used {
    state: bool,
    ctx: bool,
    widget: bool,
    /// Widget fields read inside callbacks; each is cloned when the callback is created.
    widget_fields: Vec<String>,
}

impl Used {
    fn merge(&mut self, other: &Used) {
        self.state |= other.state;
        self.ctx |= other.ctx;
        self.widget |= other.widget;
        for field in &other.widget_fields {
            if !self.widget_fields.contains(field) {
                self.widget_fields.push(field.clone());
            }
        }
    }
}

pub fn translate(input: TokenStream) -> TokenStream {
    let ts: Vec<TT> = input.into_iter().collect();
    let mut used = Used::default();
    let cx = Cx { return_widget: true, ..Cx::default() };

    let body = if ts.iter().any(|t| is_punct(Some(t), ';')) {
        block(&ts, &cx, &mut used, true)
    } else {
        into_widget(expr(&ts, &cx, &mut used))
    };

    let mut out = code("let _ = &context;");
    if used.state {
        out.extend(code("let __crust_state = context.state_handle();"));
    }
    if used.ctx {
        out.extend(code("let __crust_ctx = context.handle();"));
    }
    if used.widget {
        out.extend(code("let __crust_widget = context.widget();"));
    }
    out.extend(body);
    TokenStream::from(brace(out))
}

// ---------------------------------------------------------------------------
// Statements and expressions
// ---------------------------------------------------------------------------

/// Translates a sequence of statements. With `widget_tail`, a trailing expression
/// (no `;`) is converted into a `Widget`.
fn block(ts: &[TT], cx: &Cx, u: &mut Used, widget_tail: bool) -> TokenStream {
    let mut out = TokenStream::new();
    for (stmt, terminated) in statements(ts) {
        if stmt.is_empty() {
            out.extend(code(";"));
            continue;
        }
        if is_ident(stmt.first(), "try") && is_group(stmt.get(1), Delimiter::Brace) {
            out.extend(try_catch(&stmt, cx, u));
            continue;
        }
        if cx.return_widget && is_ident(stmt.first(), "return") {
            out.extend(code("return"));
            out.extend(into_widget(expr(&stmt[1..], cx, u)));
        } else if !terminated && widget_tail && !starts_statement(&stmt) {
            out.extend(into_widget(expr(&stmt, cx, u)));
        } else {
            out.extend(seq(&stmt, cx, u));
        }
        if terminated {
            out.extend(code(";"));
        }
    }
    out
}

fn starts_statement(stmt: &[TT]) -> bool {
    matches!(ident_str(stmt.first()).as_deref(), Some("if" | "for" | "while" | "let" | "final" | "var"))
}

/// Splits on `;` and after the block of an `if`/`for`/`while` statement.
fn statements(ts: &[TT]) -> Vec<(Vec<TT>, bool)> {
    let mut out = Vec::new();
    let mut cur: Vec<TT> = Vec::new();
    for (i, t) in ts.iter().enumerate() {
        if is_punct(Some(t), ';') {
            out.push((std::mem::take(&mut cur), true));
            continue;
        }
        cur.push(t.clone());
        let control = matches!(ident_str(cur.first()).as_deref(), Some("if" | "for" | "while" | "try"));
        let continues = is_ident(ts.get(i + 1), "else")
            || is_ident(ts.get(i + 1), "catch")
            || is_ident(ts.get(i + 1), "finally")
            || is_ident(ts.get(i + 1), "on");
        if control && is_group(Some(t), Delimiter::Brace) && !continues {
            out.push((std::mem::take(&mut cur), false));
        }
    }
    if !cur.is_empty() {
        out.push((cur, false));
    }
    out
}

/// Translates an expression, handling Dart's `cond ? a : b`.
fn expr(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    if let Some((q, c)) = ternary_split(ts) {
        let mut out = code("if");
        out.extend(seq(&ts[..q], cx, u));
        out.extend([brace(string_branch(&ts[q + 1..c], expr(&ts[q + 1..c], cx, u)))]);
        out.extend(code("else"));
        out.extend([brace(string_branch(&ts[c + 1..], expr(&ts[c + 1..], cx, u)))]);
        return out;
    }
    seq(ts, cx, u)
}

fn ternary_split(ts: &[TT]) -> Option<(usize, usize)> {
    let q = (0..ts.len()).find(|&i| {
        is_punct(ts.get(i), '?') && !is_punct(ts.get(i + 1), '.') && !is_punct(ts.get(i + 1), '?') && i > 0
    })?;
    let mut depth = 0;
    for i in q + 1..ts.len() {
        if is_punct(ts.get(i), '?') {
            depth += 1;
        } else if is_single_colon(ts, i) {
            if depth == 0 {
                return Some((q, i));
            }
            depth -= 1;
        }
    }
    None
}

/// Whether the previous output token ends an operand (so `[` means indexing, not a list).
fn ends_operand(t: Option<&TT>) -> bool {
    match t {
        Some(TT::Ident(i)) => !matches!(i.to_string().as_str(), "return" | "in" | "if" | "else" | "let" | "mut"),
        Some(TT::Literal(_)) => true,
        Some(TT::Group(g)) => g.delimiter() != Delimiter::Brace,
        _ => false,
    }
}

/// The token-by-token rewriter.
fn seq(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    let mut out: Vec<TT> = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        let t = &ts[i];
        match t {
            TT::Ident(id) => {
                let name = id.to_string();
                let next = ts.get(i + 1);
                match name.as_str() {
                    "const" | "new" if matches!(next, Some(TT::Ident(_))) => {
                        i += 1;
                        continue;
                    }
                    "final" => {
                        out.extend(code("let"));
                        i += 1;
                        continue;
                    }
                    "var" => {
                        out.extend(code("let mut"));
                        i += 1;
                        continue;
                    }
                    "null" => {
                        out.extend(code("::core::option::Option::None"));
                        i += 1;
                        continue;
                    }
                    "print" if is_group(next, Delimiter::Parenthesis) => {
                        let g = group_of(next, Delimiter::Parenthesis).unwrap();
                        let inner: Vec<TT> = g.stream().into_iter().collect();
                        let mut args = code("\"{}\",");
                        args.extend(expr(&inner, cx, u));
                        out.extend(code("::std::println!"));
                        out.push(paren(args));
                        i += 2;
                        continue;
                    }
                    "await" => {
                        let end = postfix_end(ts, i + 1);
                        let operand = expr(&ts[i + 1..end], cx, u);
                        out.extend(await_expr(operand, cx.in_async));
                        i = end;
                        continue;
                    }
                    "setState" if is_group(next, Delimiter::Parenthesis) => {
                        let g = group_of(next, Delimiter::Parenthesis).unwrap();
                        out.extend(set_state(g.stream(), cx, u));
                        i += 2;
                        continue;
                    }
                    "if" | "while" if is_group(next, Delimiter::Parenthesis) => {
                        let g = group_of(next, Delimiter::Parenthesis).unwrap();
                        let inner: Vec<TT> = g.stream().into_iter().collect();
                        out.push(t.clone());
                        out.extend(expr(&inner, cx, u));
                        i += 2;
                        continue;
                    }
                    "for" if is_group(next, Delimiter::Parenthesis) => {
                        let g = group_of(next, Delimiter::Parenthesis).unwrap();
                        match for_header(g.stream()) {
                            Some((var, iter)) => {
                                let mut inner_cx = cx.clone();
                                inner_cx.ref_vars.push(var.clone());
                                out.extend(code(&format!("for {var} in")));
                                out.extend(iter_expr(&iter, cx, u));
                                // The loop body is the following brace group.
                                if let Some(body) = group_of(ts.get(i + 2), Delimiter::Brace) {
                                    let body_ts: Vec<TT> = body.stream().into_iter().collect();
                                    out.push(brace(block(&body_ts, &inner_cx, u, false)));
                                    i += 3;
                                } else {
                                    i += 2;
                                }
                            }
                            None => {
                                out.push(t.clone());
                                i += 1;
                            }
                        }
                        continue;
                    }
                    _ => {}
                }

                // Rust macro invocation `name!(...)` (kept verbatim) or Dart null-assertion `x!`.
                if is_punct(next, '!') && !is_punct(ts.get(i + 2), '=') {
                    if let Some(TT::Group(g)) = ts.get(i + 2) {
                        let inner_cx = Cx { in_macro: true, ..cx.clone() };
                        let inner: Vec<TT> = g.stream().into_iter().collect();
                        out.push(t.clone());
                        out.push(next.unwrap().clone());
                        out.push(group(g.delimiter(), seq(&inner, &inner_cx, u)));
                        i += 3;
                    } else {
                        out.push(t.clone());
                        i += 2;
                    }
                    continue;
                }

                if is_capitalized(&name) {
                    // `Type(...)`
                    if let Some(g) = group_of(next, Delimiter::Parenthesis) {
                        out.extend(construct(&name, None, g.stream(), cx, u));
                        i += 2;
                        continue;
                    }
                    // `Type.member(...)` or `Type.member`
                    if is_punct(next, '.') && !is_punct(ts.get(i + 2), '.') {
                        if let Some(member) = ident_str(ts.get(i + 2)) {
                            if let Some(g) = group_of(ts.get(i + 3), Delimiter::Parenthesis) {
                                out.extend(construct(&name, Some(&member), g.stream(), cx, u));
                                i += 4;
                            } else {
                                out.extend(code(&format!("{name}::{}", screaming(&member))));
                                i += 3;
                            }
                            continue;
                        }
                    }
                    out.push(t.clone());
                    i += 1;
                    continue;
                }

                // `widget.field` inside a callback uses a copy made when the
                // callback was created (the configuration itself is borrowed).
                if name == "widget" && cx.in_closure && is_punct(next, '.') {
                    if let Some(field) = ident_str(ts.get(i + 2)) {
                        let field = snake(&field);
                        if !u.widget_fields.contains(&field) {
                            u.widget_fields.push(field.clone());
                        }
                        u.widget = true;
                        out.extend(code(&format!("__crust_widget_{field}")));
                        i += 3;
                        i = field_chain(ts, i, cx, u, &mut out);
                        continue;
                    }
                }

                // `self.field` inside a callback reads the current state.
                if name == "self" && cx.in_closure && !cx.in_set_state && is_punct(next, '.') {
                    let (read, end) = state_read(ts, i, cx, u);
                    if let Some(read) = read {
                        u.state = true;
                        out.extend(read);
                        i = end;
                        continue;
                    }
                }

                // Lowercase identifiers.
                let (base, chain_clone): (TokenStream, bool) = match name.as_str() {
                    "context" if cx.in_closure && !cx.context_shadowed => {
                        u.ctx = true;
                        (code("(&__crust_ctx)"), false)
                    }
                    "widget" if is_punct(next, '.') && !cx.in_closure => {
                        u.widget = true;
                        (code("__crust_widget"), true)
                    }
                    "self" if cx.in_set_state => (code("__this"), false),
                    "self" => (code("self"), !cx.in_closure),
                    n if cx.ref_vars.iter().any(|v| v == n) => (code(n), true),
                    _ => (TokenStream::from(t.clone()), false),
                };
                out.extend(base);
                i += 1;
                if chain_clone {
                    i = field_chain(ts, i, cx, u, &mut out);
                } else if let Some(g) = group_of(ts.get(i), Delimiter::Parenthesis) {
                    // A plain function call: rewrite the arguments.
                    let args = parse_args(g.stream());
                    let items = args.into_iter().map(|a| expr(&a.tokens, cx, u)).collect();
                    out.push(paren(comma_list(items)));
                    i += 1;
                }
            }
            // Dart's typed list literal `<Widget>[...]`: drop the type arguments.
            TT::Punct(p)
                if p.as_char() == '<'
                    && !ends_operand(out.last())
                    && matches!(ts.get(i + 1), Some(TT::Ident(_)))
                    && is_punct(ts.get(i + 2), '>')
                    && is_group(ts.get(i + 3), Delimiter::Bracket) =>
            {
                i += 3;
            }
            TT::Punct(p) if p.as_char() == '.' => {
                if let Some(member) = ident_str(ts.get(i + 1)) {
                    i = member_access(ts, i, &member, cx, u, &mut out);
                } else {
                    out.push(t.clone());
                    i += 1;
                }
            }
            TT::Punct(p) if (p.as_char() == '+' || p.as_char() == '-') && is_joint_punct(Some(t), p.as_char()) => {
                if is_punct(ts.get(i + 1), p.as_char()) {
                    // Dart's `x++` / `x--`.
                    out.extend(code(if p.as_char() == '+' { "+= 1" } else { "-= 1" }));
                    i += 2;
                } else {
                    out.push(t.clone());
                    i += 1;
                }
            }
            TT::Group(g) if g.delimiter() == Delimiter::Parenthesis => {
                // `() { ... }`, `(v) => ...` and their `async` variants.
                let is_async = is_ident(ts.get(i + 1), "async");
                let body_at = if is_async { i + 2 } else { i + 1 };
                let is_closure = !ends_operand(out.last())
                    && (is_fat_arrow(ts, body_at) || is_group(ts.get(body_at), Delimiter::Brace));
                if is_closure {
                    let params = closure_params(g.stream());
                    let (body, consumed) = if is_fat_arrow(ts, body_at) {
                        (ClosureBody::Expr(ts[body_at + 2..].to_vec()), ts.len() - i)
                    } else {
                        let b = group_of(ts.get(body_at), Delimiter::Brace).unwrap();
                        (ClosureBody::Block(b.stream().into_iter().collect()), body_at + 1 - i)
                    };
                    out.extend(closure(&params, body, cx, u, is_async));
                    i += consumed;
                } else {
                    let inner: Vec<TT> = g.stream().into_iter().collect();
                    out.push(paren(expr(&inner, cx, u)));
                    i += 1;
                }
            }
            TT::Group(g) if g.delimiter() == Delimiter::Bracket => {
                let inner: Vec<TT> = g.stream().into_iter().collect();
                if ends_operand(out.last()) {
                    out.push(group(Delimiter::Bracket, expr(&inner, cx, u)));
                    // Indexing in Dart produces a value; in Rust it produces a
                    // place, so copy it out unless the chain continues or it is
                    // the target of an assignment.
                    let next = ts.get(i + 1);
                    let continues = is_punct(next, '.') || is_group(next, Delimiter::Bracket);
                    let assigns = (is_punct(next, '=') && !is_punct(ts.get(i + 2), '='))
                        || (matches!(next, Some(TT::Punct(p)) if "+-*/%".contains(p.as_char()))
                            && is_punct(ts.get(i + 2), '='));
                    if !continues && !assigns {
                        out.extend(code(".clone()"));
                    }
                } else {
                    out.extend(list(&inner, cx, u));
                }
                i += 1;
            }
            TT::Group(g) if g.delimiter() == Delimiter::Brace && is_map_literal(g) => {
                // A Dart map literal: `{"page": 1, "tags": ["a"]}` → JSON.
                out.extend(map_literal(g, cx, u));
                i += 1;
            }
            TT::Group(g) if g.delimiter() == Delimiter::Brace => {
                let inner: Vec<TT> = g.stream().into_iter().collect();
                out.push(brace(block(&inner, cx, u, false)));
                i += 1;
            }
            // Dart's null assertion `value!`.
            TT::Punct(p)
                if p.as_char() == '!'
                    && ends_operand(out.last())
                    && !is_punct(ts.get(i + 1), '=')
                    && !is_group(ts.get(i + 1), Delimiter::Parenthesis) =>
            {
                out.extend(code(".clone().unwrap()"));
                i += 1;
            }
            TT::Literal(lit) if !cx.in_macro => {
                out.extend(string_literal(lit, cx, u).unwrap_or_else(|| TokenStream::from(t.clone())));
                i += 1;
            }
            _ => {
                out.push(t.clone());
                i += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// Handles `.member` / `.method(args)` after an expression.
fn member_access(ts: &[TT], i: usize, member: &str, cx: &Cx, u: &mut Used, out: &mut Vec<TT>) -> usize {
    let call = group_of(ts.get(i + 2), Delimiter::Parenthesis);
    // Dart getters/methods that are spelled differently in Rust.
    let mapped: Option<&str> = match (member, call.is_some()) {
        ("length", false) => Some(".len()"),
        ("isEmpty", false) => Some(".is_empty()"),
        ("isNotEmpty", false) => Some(".len().gt(&0)"),
        ("toList", true) => Some(".collect::<::std::vec::Vec<_>>()"),
        ("first", false) => Some(".first().cloned().unwrap()"),
        ("last", false) => Some(".last().cloned().unwrap()"),
        ("single", false) => Some(".first().cloned().unwrap()"),
        _ => None,
    };
    if let Some(m) = mapped {
        out.extend(code(m));
        return i + if call.is_some() { 3 } else { 2 };
    }
    // Flutter 3.27's `color.withValues(alpha: 0.5)`.
    if member == "withValues" {
        if let Some(g) = call {
            for a in parse_args(g.stream()) {
                let v = expr(&a.tokens, cx, u);
                let (method, scaled) = match a.name.as_deref() {
                    Some("alpha") => ("with_opacity", false),
                    Some("red") => ("with_red", true),
                    Some("green") => ("with_green", true),
                    Some("blue") => ("with_blue", true),
                    _ => continue,
                };
                out.extend(code(&format!(".{method}")));
                if scaled {
                    let mut inner = TokenStream::new();
                    let mut conv = TokenStream::from(paren(v));
                    conv.extend(code("as f32 * 255.0"));
                    let mut rounded = TokenStream::from(paren(conv));
                    rounded.extend(code(".round() as u8"));
                    inner.extend(rounded);
                    out.push(paren(inner));
                } else {
                    out.push(paren(v));
                }
            }
            return i + 3;
        }
    }
    if let Some(shade) = member.strip_prefix("shade").filter(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()) {
        out.extend(code(&format!(".shade({shade})")));
        return i + 2;
    }
    let method = snake(member);
    out.extend(code(&format!(".{method}")));
    match call {
        Some(g) => {
            let args = parse_args(g.stream());
            let (named, positional): (Vec<Arg>, Vec<Arg>) = args.into_iter().partition(|a| a.name.is_some());
            let pos = positional.into_iter().map(|a| expr(&a.tokens, cx, u)).collect();
            out.push(paren(comma_list(pos)));
            for a in named {
                builder_call(a.name.as_deref().unwrap(), &a.tokens, cx, u, out);
            }
            i + 3
        }
        None => i + 2,
    }
}

/// After `self` / `widget` / a loop variable: copies a field chain like `.a.b[0].c`
/// and appends `.clone()` when it ends on a field (so values can be moved out of a reference).
fn field_chain(ts: &[TT], mut i: usize, cx: &Cx, u: &mut Used, out: &mut Vec<TT>) -> usize {
    let mut fields = 0;
    loop {
        if is_punct(ts.get(i), '.') && !is_punct(ts.get(i + 1), '.') {
            let Some(name) = ident_str(ts.get(i + 1)) else { break };
            let is_call = is_group(ts.get(i + 2), Delimiter::Parenthesis);
            let is_getter = matches!(name.as_str(), "length" | "isEmpty" | "isNotEmpty" | "toList" | "first" | "last" | "single")
                || name.starts_with("shade");
            if is_call || is_getter {
                return i; // let the main loop handle the method call
            }
            out.extend(code(&format!(".{}", snake(&name))));
            fields += 1;
            i += 2;
        } else if let Some(g) = group_of(ts.get(i), Delimiter::Bracket) {
            let inner: Vec<TT> = g.stream().into_iter().collect();
            out.push(group(Delimiter::Bracket, expr(&inner, cx, u)));
            i += 1;
        } else {
            break;
        }
    }
    let assigned = is_punct(ts.get(i), '=')
        || (is_punct(ts.get(i + 1), '=')
            && matches!(ts.get(i), Some(TT::Punct(p)) if p.spacing() == proc_macro2::Spacing::Joint && "+-*/%".contains(p.as_char())));
    if fields > 0 && !assigned {
        out.extend(code(".clone()"));
    }
    i
}

fn string_literal(lit: &proc_macro2::Literal, cx: &Cx, u: &mut Used) -> Option<TokenStream> {
    let value = string_value(lit)?;
    if !value.contains('$') {
        return None;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && chars.get(i + 1) == Some(&'{') {
            let mut depth = 0;
            let mut j = i + 1;
            while j < chars.len() {
                match chars[j] {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            pieces.push(Piece::Text(std::mem::take(&mut text)));
            pieces.push(Piece::Expr(chars[i + 2..j.min(chars.len())].iter().collect()));
            i = j + 1;
        } else if chars[i] == '$' && chars.get(i + 1).map(|c| c.is_alphabetic() || *c == '_').unwrap_or(false) {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            pieces.push(Piece::Text(std::mem::take(&mut text)));
            pieces.push(Piece::Expr(chars[i + 1..j].iter().collect()));
            i = j;
        } else {
            text.push(chars[i]);
            i += 1;
        }
    }
    pieces.push(Piece::Text(text));
    Some(format_pieces(pieces, |ts| {
        let v: Vec<TT> = ts.into_iter().collect();
        dart_display(expr(&v, cx, u))
    }))
}

// ---------------------------------------------------------------------------
// Constructors
// ---------------------------------------------------------------------------

/// Translates an argument value. Returns `None` for `null` (the builder is skipped).
fn value(name: Option<&str>, kind: Kind, ts: &[TT], cx: &Cx, u: &mut Used) -> Option<TokenStream> {
    if ts.len() == 1 && is_ident(ts.first(), "null") {
        return None;
    }
    let wants_float = match kind {
        Kind::Float => true,
        Kind::Int => false,
        Kind::Any => name.map(|n| !INT_PARAMS.contains(&n)).unwrap_or(false),
    };
    if wants_float {
        if let Some(f) = int_to_float(ts) {
            return Some(f);
        }
    }
    Some(expr(ts, cx, u))
}

fn builder_call(name: &str, ts: &[TT], cx: &Cx, u: &mut Used, out: &mut Vec<TT>) {
    // `routes: { "/a": (context) => A(), ... }` → one `.route(...)` per entry.
    if name == "routes" {
        if let Some(g) = group_of(ts.first(), Delimiter::Brace) {
            for entry in split_commas(&g.stream().into_iter().collect::<Vec<_>>()) {
                if let Some(colon) = (0..entry.len()).find(|&k| is_single_colon(&entry, k)) {
                    let mut args = expr(&entry[..colon], cx, u);
                    args.extend(code(","));
                    args.extend(expr(&entry[colon + 1..], cx, u));
                    out.extend(code(".route"));
                    out.push(paren(args));
                }
            }
            return;
        }
    }
    // `builder:`, `itemBuilder:`, `errorBuilder:` … return widgets.
    let cx = &Cx { widget_closure: name.to_ascii_lowercase().ends_with("builder"), ..cx.clone() };
    if let Some(v) = value(Some(name), Kind::Any, ts, cx, u) {
        out.extend(code(&format!(".{}", snake(name))));
        out.push(paren(v));
    }
}

fn construct(ty: &str, member: Option<&str>, args: TokenStream, cx: &Cx, u: &mut Used) -> TokenStream {
    let mut args = parse_args(args);
    let key = args.iter().position(|a| a.name.as_deref() == Some("key")).map(|k| args.remove(k));

    if ty == "ListView" && member == Some("builder") {
        return list_view_builder(args, cx, u);
    }
    if ty == "Color" && member.is_none() && args.len() == 1 && args[0].name.is_none() {
        let mut out = code("::crust::color::Color");
        out.extend([paren(expr(&args[0].tokens, cx, u))]);
        return out;
    }

    let mut out: Vec<TT> = Vec::new();
    match spec(ty, member) {
        Some(sp) => {
            let (named, positional): (Vec<Arg>, Vec<Arg>) = args.into_iter().partition(|a| a.name.is_some());
            let mut named: Vec<Arg> = named;
            let mut call_args = Vec::new();
            for (idx, (pname, default, kind)) in sp.params.iter().enumerate() {
                // `builder:` parameters take a closure that returns a widget.
                let cx = &Cx { widget_closure: pname.to_ascii_lowercase().ends_with("builder"), ..cx.clone() };
                let v = if let Some(p) = positional.get(idx) {
                    value(None, *kind, &p.tokens, cx, u)
                } else if let Some(k) = named.iter().position(|a| a.name.as_deref() == Some(*pname)) {
                    let a = named.remove(k);
                    value(Some(pname), *kind, &a.tokens, cx, u)
                } else {
                    None
                };
                match (v, default) {
                    (Some(v), _) => call_args.push(v),
                    (None, Some(d)) => call_args.push(code(d)),
                    (None, None) => {
                        return compile_error(&format!("`{ty}` needs the `{pname}` argument"));
                    }
                }
            }
            out.extend(code(sp.func));
            out.push(paren(comma_list(call_args)));
            for a in named {
                builder_call(a.name.as_deref().unwrap(), &a.tokens, cx, u, &mut out);
            }
        }
        None => {
            // A user-defined widget or type.
            let has_named = args.iter().any(|a| a.name.is_some());
            if let Some(m) = member {
                let (named, positional): (Vec<Arg>, Vec<Arg>) = args.into_iter().partition(|a| a.name.is_some());
                out.extend(code(&format!("{ty}::{}", snake(m))));
                let pos = positional.into_iter().map(|a| expr(&a.tokens, cx, u)).collect();
                out.push(paren(comma_list(pos)));
                for a in named {
                    builder_call(a.name.as_deref().unwrap(), &a.tokens, cx, u, &mut out);
                }
            } else if !has_named && !args.is_empty() {
                out.extend(code(ty));
                let pos = args.into_iter().map(|a| expr(&a.tokens, cx, u)).collect();
                out.push(paren(comma_list(pos)));
            } else {
                // `MyWidget(title: "x")` → `MyWidget { title: Into::into("x") }`
                let mut fields = Vec::new();
                for a in args {
                    let Some(name) = a.name else {
                        return compile_error(&format!("`{ty}`: mix of positional and named arguments"));
                    };
                    let mut f = code(&format!("{}: ::core::convert::Into::into", snake(&name)));
                    f.extend([paren(expr(&a.tokens, cx, u))]);
                    fields.push(f);
                }
                out.extend(code(ty));
                out.push(brace(comma_list(fields)));
            }
        }
    }

    let result: TokenStream = out.into_iter().collect();
    match key {
        Some(k) => {
            let mut w = into_widget(result);
            w.extend(code(".with_key"));
            w.extend([paren(expr(&k.tokens, cx, u))]);
            w
        }
        None => result,
    }
}

/// `ListView.builder(itemCount: n, itemBuilder: (context, index) => ...)` is built
/// eagerly, so the item builder may borrow `self` and `context` like in Flutter.
fn list_view_builder(args: Vec<Arg>, cx: &Cx, u: &mut Used) -> TokenStream {
    let mut count = None;
    let mut builder = None;
    let mut rest = Vec::new();
    for a in args {
        match a.name.as_deref() {
            Some("itemCount") => count = Some(a.tokens),
            Some("itemBuilder") => builder = Some(a.tokens),
            _ => rest.push(a),
        }
    }
    let (Some(count), Some(builder)) = (count, builder) else {
        return compile_error("ListView.builder needs `itemCount` and `itemBuilder`");
    };
    let Some(params_group) = group_of(builder.first(), Delimiter::Parenthesis) else {
        return compile_error("`itemBuilder` must be a closure like `(context, index) => ...`");
    };
    let params = closure_params(params_group.stream());
    let ctx_name = params.first().cloned().unwrap_or_else(|| "_".into());
    let idx_name = params.get(1).cloned().unwrap_or_else(|| "_".into());

    let item = if is_fat_arrow(&builder, 1) {
        expr(&builder[3..], cx, u)
    } else if let Some(b) = group_of(builder.get(1), Delimiter::Brace) {
        let body: Vec<TT> = b.stream().into_iter().collect();
        let inner = Cx { return_widget: false, ..cx.clone() };
        // `(|| { ... })()`: an immediately-invoked closure, so `return` works as in Dart.
        let mut closure = code("||");
        closure.extend([brace(block(&body, &inner, u, false))]);
        let mut call = TokenStream::from(paren(closure));
        call.extend([paren(TokenStream::new())]);
        call
    } else {
        return compile_error("`itemBuilder` must be a closure like `(context, index) => ...`");
    };

    let mut body = TokenStream::new();
    if ctx_name != "context" && ctx_name != "_" {
        body.extend(code(&format!("let {ctx_name} = &mut *context;")));
    }
    body.extend(code("__items.push"));
    body.extend([paren(into_widget(item))]);
    body.extend(code(";"));

    let mut items = code("let mut __items: ::std::vec::Vec<::crust::framework::Widget> = ::std::vec::Vec::new();");
    items.extend(code(&format!("for {idx_name} in 0..")));
    items.extend([paren(expr(&count, cx, u))]);
    items.extend([brace(body)]);
    items.extend(code("__items"));

    let mut out: Vec<TT> = code("ListView::new").into_iter().collect();
    out.push(paren(TokenStream::from(brace(items))));
    for a in rest {
        if let Some(name) = a.name.as_deref() {
            builder_call(name, &a.tokens, cx, u, &mut out);
        }
    }
    out.into_iter().collect()
}

// ---------------------------------------------------------------------------
// Lists
// ---------------------------------------------------------------------------

/// `[a, if (c) b else d, for (x in xs) e, ...more]` → `Vec<Widget>`.
fn list(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    let elements = split_commas(ts);
    // A list of plain values (`["pdf", "png"]`, `[1, 2]`) is a `Vec` of those
    // values, not of widgets.
    let is_value = |e: &Vec<TT>| match e.as_slice() {
        [TT::Literal(_)] => true,
        // Tuples, e.g. `columnWidths: [(0, FixedColumnWidth(120))]`.
        [TT::Group(g)] => g.delimiter() == Delimiter::Parenthesis,
        _ => false,
    };
    if !elements.is_empty() && elements.iter().all(is_value) {
        let items = elements.into_iter().map(|e| expr(&e, cx, u)).collect();
        let mut out = code("::std::vec!");
        out.extend([group(Delimiter::Bracket, comma_list(items))]);
        return out;
    }
    let mut body = code("let mut __list: ::std::vec::Vec<::crust::framework::Widget> = ::std::vec::Vec::new();");
    for element in elements {
        body.extend(list_element(&element, cx, u));
    }
    body.extend(code("__list"));
    TokenStream::from(brace(body))
}

fn list_element(el: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    // Spread: `...items`
    if el.len() > 3 && (0..3).all(|k| is_punct(el.get(k), '.')) {
        let mut items = code("::core::iter::IntoIterator::into_iter");
        items.extend([paren(expr(&el[3..], cx, u))]);
        items.extend(code(".map(|__w| ::crust::framework::IntoWidget::into_widget(__w))"));
        let mut out = code("__list.extend");
        out.extend([paren(items)]);
        out.extend(code(";"));
        return out;
    }
    // `if (cond) element [else element]`
    if is_ident(el.first(), "if") {
        if let Some(g) = group_of(el.get(1), Delimiter::Parenthesis) {
            let cond: Vec<TT> = g.stream().into_iter().collect();
            let rest = &el[2..];
            let else_at = rest.iter().position(|t| is_ident(Some(t), "else"));
            let (then_part, else_part) = match else_at {
                Some(k) => (&rest[..k], Some(&rest[k + 1..])),
                None => (rest, None),
            };
            let mut out = code("if");
            out.extend(expr(&cond, cx, u));
            out.extend([brace(list_element(then_part, cx, u))]);
            if let Some(e) = else_part {
                out.extend(code("else"));
                out.extend([brace(list_element(e, cx, u))]);
            }
            return out;
        }
    }
    // `for (x in xs) element`
    if is_ident(el.first(), "for") {
        if let Some(g) = group_of(el.get(1), Delimiter::Parenthesis) {
            if let Some((var, iter)) = for_header(g.stream()) {
                let mut inner = cx.clone();
                inner.ref_vars.push(var.clone());
                let mut out = code(&format!("for {var} in"));
                out.extend(iter_expr(&iter, cx, u));
                out.extend([brace(list_element(&el[2..], &inner, u))]);
                return out;
            }
        }
    }
    let mut out = code("__list.push");
    out.extend([paren(into_widget(expr(el, cx, u)))]);
    out.extend(code(";"));
    out
}

/// Parses `final x in items` / `var x in items` / `x in items`.
fn for_header(stream: TokenStream) -> Option<(String, Vec<TT>)> {
    let ts: Vec<TT> = stream.into_iter().collect();
    let in_at = ts.iter().position(|t| is_ident(Some(t), "in"))?;
    let var = ident_str(ts[..in_at].last())?;
    Some((var, ts[in_at + 1..].to_vec()))
}

/// Iterates by reference unless the iterable is a range.
fn iter_expr(iter: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    let is_range = iter.windows(2).any(|w| is_punct(w.first(), '.') && is_punct(w.get(1), '.'));
    let e = expr(iter, cx, u);
    if is_range {
        TokenStream::from(paren(e))
    } else {
        let mut out = code("&");
        out.extend([paren(e)]);
        out
    }
}

// ---------------------------------------------------------------------------
// Closures and setState
// ---------------------------------------------------------------------------

enum ClosureBody {
    Expr(Vec<TT>),
    Block(Vec<TT>),
}

/// Parameter names from `(a, b)`, `(BuildContext context)`, `(_)`.
fn closure_params(stream: TokenStream) -> Vec<String> {
    let ts: Vec<TT> = stream.into_iter().collect();
    split_commas(&ts)
        .into_iter()
        .filter_map(|p| match p.last() {
            Some(TT::Ident(i)) => Some(i.to_string()),
            _ => None,
        })
        .collect()
}

fn closure(params: &[String], body: ClosureBody, cx: &Cx, u: &mut Used, is_async: bool) -> TokenStream {
    let returns_widget = cx.widget_closure;
    let inner_cx = Cx {
        in_closure: true,
        context_shadowed: cx.context_shadowed || params.iter().any(|p| p == "context"),
        in_set_state: false,
        return_widget: returns_widget,
        ref_vars: cx.ref_vars.iter().filter(|v| !params.contains(v)).cloned().collect(),
        in_macro: false,
        in_async: is_async || cx.in_async,
        widget_closure: false,
    };
    let mut inner_used = Used::default();
    // An async callback runs its body as a task; anything thrown is reported,
    // like an unhandled exception in Dart.
    let body_ts = match (body, is_async) {
        (ClosureBody::Expr(ts), false) => {
            let e = expr(&ts, &inner_cx, &mut inner_used);
            if returns_widget {
                into_widget(e)
            } else {
                e
            }
        }
        (ClosureBody::Block(ts), false) => {
            TokenStream::from(brace(block(&ts, &inner_cx, &mut inner_used, returns_widget)))
        }
        (body, true) => {
            let mut statements = match body {
                ClosureBody::Expr(ts) => {
                    let mut e = expr(&ts, &inner_cx, &mut inner_used);
                    e.extend(code(";"));
                    e
                }
                ClosureBody::Block(ts) => block(&ts, &inner_cx, &mut inner_used, false),
            };
            statements.extend(code("::core::result::Result::<(), ::crust::runtime::DynError>::Ok(())"));
            TokenStream::from(brace(async_body(statements, &inner_used)))
        }
    };
    u.merge(&inner_used);

    let mut out = TokenStream::new();
    if inner_used.state {
        out.extend(code("let __crust_state = __crust_state.clone();"));
    }
    if inner_used.ctx {
        out.extend(code("let __crust_ctx = __crust_ctx.clone();"));
    }
    for field in &inner_used.widget_fields {
        // Outside a callback the configuration is still borrowed; inside one we
        // already hold a copy.
        let source = if cx.in_closure { format!("__crust_widget_{field}") } else { format!("__crust_widget.{field}") };
        out.extend(code(&format!("let __crust_widget_{field} = {source}.clone();")));
    }
    out.extend(code(&format!("move |{}|", params.join(", "))));
    out.extend(body_ts);
    TokenStream::from(brace(out))
}

/// Wraps the statements of an `async` callback in a task that reports errors.
fn async_body(statements: TokenStream, used: &Used) -> TokenStream {
    let mut inner = code("async");
    inner.extend([brace(statements)]);
    inner.extend(code(".await"));
    let mut run = code("let __crust_result: ::core::result::Result<(), ::crust::runtime::DynError> =");
    run.extend(inner);
    run.extend(code(";"));
    run.extend(code(
        "if let ::core::result::Result::Err(__e) = __crust_result { ::crust::runtime::report_error(&__e); }",
    ));
    let mut task = code("async move");
    task.extend([brace(run)]);
    let mut spawn = TokenStream::new();
    // The callback may run many times, so each run gets its own handles.
    if used.state {
        spawn.extend(code("let __crust_state = __crust_state.clone();"));
    }
    if used.ctx {
        spawn.extend(code("let __crust_ctx = __crust_ctx.clone();"));
    }
    for field in &used.widget_fields {
        spawn.extend(code(&format!("let __crust_widget_{field} = __crust_widget_{field}.clone();")));
    }
    spawn.extend(code("::crust::spawn"));
    spawn.extend([paren(task)]);
    spawn.extend(code(";"));
    spawn
}

/// `await x`: unwraps a `Result` as a thrown error inside `async` callbacks.
fn await_expr(operand: TokenStream, in_async: bool) -> TokenStream {
    let mut awaited = TokenStream::from(paren(operand));
    awaited.extend(code(".await"));
    if !in_async {
        return TokenStream::from(paren(awaited));
    }
    let mut wrap = code("::crust::runtime::AwaitWrap::new");
    wrap.extend([paren(awaited)]);
    let mut reference = code("&");
    reference.extend(wrap);
    let mut call = TokenStream::from(paren(reference));
    call.extend(code(".__crust_await()?"));
    let mut body = code(
        "use ::crust::runtime::{AwaitViaResult as _, AwaitViaValue as _};",
    );
    body.extend(call);
    TokenStream::from(brace(body))
}

/// The end of the postfix expression starting at `i` (`a.b(c)[0].d`).
fn postfix_end(ts: &[TT], i: usize) -> usize {
    let mut j = match ts.get(i) {
        Some(TT::Ident(_)) | Some(TT::Literal(_)) | Some(TT::Group(_)) => i + 1,
        _ => return i,
    };
    loop {
        if is_group(ts.get(j), Delimiter::Parenthesis) || is_group(ts.get(j), Delimiter::Bracket) {
            j += 1;
        } else if is_punct(ts.get(j), '.') && matches!(ts.get(j + 1), Some(TT::Ident(_))) {
            j += 2;
        } else if is_punct(ts.get(j), '!') && !is_punct(ts.get(j + 1), '=') {
            j += 1;
        } else {
            return j;
        }
    }
}

/// Prints an interpolated value the way Dart does (JSON strings unquoted).
fn dart_display(value: TokenStream) -> TokenStream {
    let mut arg = code("&");
    arg.extend([paren(value)]);
    let mut wrap = code("::crust::dsl::DartStr");
    wrap.extend([paren(arg)]);
    let mut reference = code("&");
    reference.extend(wrap);
    let mut call = TokenStream::from(paren(reference));
    call.extend(code(".dart_display()"));
    let mut body = code(
        "use ::crust::dsl::{DartDisplayViaJson as _, DartDisplayViaOption as _, DartDisplayViaDisplay as _};",
    );
    body.extend(call);
    TokenStream::from(brace(body))
}

/// `self.a.b` inside a callback: reads the current state through its handle.
/// Returns `None` when `self` isn't followed by a field.
fn state_read(ts: &[TT], i: usize, cx: &Cx, u: &mut Used) -> (Option<TokenStream>, usize) {
    let mut fields = TokenStream::new();
    let mut j = i + 1;
    let mut count = 0;
    loop {
        if is_punct(ts.get(j), '.') && !is_punct(ts.get(j + 1), '.') {
            let Some(name) = ident_str(ts.get(j + 1)) else { break };
            let is_call = is_group(ts.get(j + 2), Delimiter::Parenthesis);
            let is_getter = matches!(name.as_str(), "length" | "isEmpty" | "isNotEmpty" | "toList" | "first" | "last");
            if is_call || is_getter {
                break;
            }
            fields.extend(code(&format!(".{}", snake(&name))));
            count += 1;
            j += 2;
        } else if let Some(g) = group_of(ts.get(j), Delimiter::Bracket) {
            let inner: Vec<TT> = g.stream().into_iter().collect();
            fields.extend([group(Delimiter::Bracket, expr(&inner, cx, u))]);
            j += 1;
        } else {
            break;
        }
    }
    if count == 0 {
        return (None, i);
    }
    u.state = true;
    let mut out = code("__crust_state.read(|__s| __s");
    out.extend(fields);
    out.extend(code(".clone()).expect(\"crust: this widget is no longer in the tree\")"));
    (Some(out), j)
}

/// Whether a brace group looks like a Dart map literal (`{"a": 1}`).
fn is_map_literal(g: &proc_macro2::Group) -> bool {
    let ts: Vec<TT> = g.stream().into_iter().collect();
    matches!(ts.first(), Some(TT::Literal(l)) if l.to_string().starts_with('"')) && is_single_colon(&ts, 1)
}

/// `{"a": 1, "b": [x]}` → `::crust::http::json!({"a": (1), "b": [(x)]})`.
fn map_literal(g: &proc_macro2::Group, cx: &Cx, u: &mut Used) -> TokenStream {
    let ts: Vec<TT> = g.stream().into_iter().collect();
    let mut entries = Vec::new();
    for entry in split_commas(&ts) {
        let Some(colon) = (0..entry.len()).find(|&k| is_single_colon(&entry, k)) else {
            return compile_error("a map entry must be written as \"key\": value");
        };
        let key = match &entry[..colon] {
            [TT::Literal(l)] => TokenStream::from(TT::Literal(l.clone())),
            [TT::Ident(id)] => TokenStream::from(TT::Literal(proc_macro2::Literal::string(&id.to_string()))),
            other => expr(other, cx, u),
        };
        let mut pair = key;
        pair.extend(code(":"));
        pair.extend(json_value(&entry[colon + 1..], cx, u));
        entries.push(pair);
    }
    let mut out = code("::crust::http::json!");
    out.extend([paren(TokenStream::from(brace(comma_list(entries))))]);
    out
}

/// One value inside a map literal: nested maps and lists stay JSON.
fn json_value(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    if let [TT::Group(g)] = ts {
        if g.delimiter() == Delimiter::Brace && is_map_literal(g) {
            let inner = map_literal(g, cx, u);
            // Inside `json!`, a nested object is written with braces again.
            let ts: Vec<TT> = inner.into_iter().collect();
            if let Some(TT::Group(paren_group)) = ts.last() {
                return paren_group.stream();
            }
        }
        if g.delimiter() == Delimiter::Bracket {
            let items = split_commas(&g.stream().into_iter().collect::<Vec<_>>())
                .into_iter()
                .map(|item| json_value(&item, cx, u))
                .collect();
            return TokenStream::from(group(Delimiter::Bracket, comma_list(items)));
        }
    }
    TokenStream::from(paren(expr(ts, cx, u)))
}

/// `try { } on T catch (e) { } catch (e) { } finally { }`.
fn try_catch(stmt: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    if !cx.in_async {
        return compile_error("try/catch is only available inside an `async` callback: `() async { try { ... } }`");
    }
    let body: Vec<TT> = group_of(stmt.get(1), Delimiter::Brace).unwrap().stream().into_iter().collect();
    let mut statements = block(&body, cx, u, false);
    statements.extend(code("::core::result::Result::<(), ::crust::runtime::DynError>::Ok(())"));
    let mut attempt = code("async");
    attempt.extend([brace(statements)]);
    attempt.extend(code(".await"));

    // Collect the clauses that follow.
    let mut clauses: Vec<(Option<String>, String, Vec<TT>)> = Vec::new();
    let mut finally: Option<Vec<TT>> = None;
    let mut i = 2;
    while i < stmt.len() {
        if is_ident(stmt.get(i), "finally") {
            if let Some(g) = group_of(stmt.get(i + 1), Delimiter::Brace) {
                finally = Some(g.stream().into_iter().collect());
                i += 2;
                continue;
            }
        }
        let on_type = if is_ident(stmt.get(i), "on") { ident_str(stmt.get(i + 1)) } else { None };
        if on_type.is_some() {
            i += 2;
        }
        if is_ident(stmt.get(i), "catch") {
            let name = group_of(stmt.get(i + 1), Delimiter::Parenthesis)
                .and_then(|g| ident_str(g.stream().into_iter().next().as_ref()))
                .unwrap_or_else(|| "_".to_string());
            let Some(g) = group_of(stmt.get(i + 2), Delimiter::Brace) else {
                return compile_error("`catch (e)` must be followed by a block");
            };
            clauses.push((on_type, name, g.stream().into_iter().collect()));
            i += 3;
            continue;
        }
        break;
    }

    // Innermost: anything not caught is reported, like Dart.
    let mut handler = code("::crust::runtime::report_error(&__crust_error);");
    for (on_type, name, block_ts) in clauses.into_iter().rev() {
        let translated = block(&block_ts, cx, u, false);
        handler = match on_type {
            Some(ty) => {
                let mut arm = code(&format!(
                    "match __crust_error.downcast::<{ty}>() {{ ::core::result::Result::Ok(__crust_boxed) => {{ let {name} = *__crust_boxed; "
                ));
                arm.extend(translated);
                arm.extend(code("}, ::core::result::Result::Err(__crust_error) => {"));
                arm.extend(handler);
                arm.extend(code("} }"));
                arm
            }
            None => {
                let mut arm = code(&format!("let {name} = __crust_error;"));
                arm.extend(translated);
                arm
            }
        };
    }

    let mut out = code("let __crust_try =");
    out.extend(attempt);
    out.extend(code(";"));
    out.extend(code("if let ::core::result::Result::Err(__crust_error) = __crust_try"));
    out.extend([brace(handler)]);
    if let Some(f) = finally {
        out.extend([brace(block(&f, cx, u, false))]);
    }
    TokenStream::from(brace(out))
}

/// `setState(() { self.count++; })` → `__crust_state.set_state(|__this| { __this.count += 1; })`.
fn set_state(args: TokenStream, cx: &Cx, u: &mut Used) -> TokenStream {
    let ts: Vec<TT> = args.into_iter().collect();
    let inner_cx = Cx { in_set_state: true, return_widget: false, ..cx.clone() };
    let body = if is_group(ts.first(), Delimiter::Parenthesis) && is_fat_arrow(&ts, 1) {
        let mut b = expr(&ts[3..], &inner_cx, u);
        b.extend(code(";"));
        b
    } else if let (true, Some(g)) = (is_group(ts.first(), Delimiter::Parenthesis), group_of(ts.get(1), Delimiter::Brace)) {
        let inner: Vec<TT> = g.stream().into_iter().collect();
        block(&inner, &inner_cx, u, false)
    } else {
        return compile_error("setState expects a closure: setState(() { ... })");
    };
    u.state = true;
    let mut closure = code("|__this|");
    closure.extend([brace(body)]);
    let mut out = code("__crust_state.set_state");
    out.extend([paren(closure)]);
    out
}
