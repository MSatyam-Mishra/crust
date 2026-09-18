//! `swift!` — translates SwiftUI-style view code into `crust::swiftui` calls.
//!
//! ```text
//! VStack(spacing: 12) {                         VStack::new(vec![
//!     Text("Count: {self.count}").font(.title)     Text::new(format!(..)).font(Font::TITLE),
//!     Button("+") { self.count += 1 }       →       Button::text("+", move || set_state(..)),
//! }                                             ]).spacing(12.0)
//! .padding()                                    .padding(16.0)
//! ```
//!
//! * Views inside `{ }` need no separators (newlines are fine), like a SwiftUI view builder.
//! * `.member` shorthand is resolved from where it is used: `.font(.title)` → `Font::TITLE`,
//!   `.foregroundColor(.blue)` → `SwiftColors::BLUE`, `VStack(alignment: .leading)`, …
//! * `$self.name` creates a [`Binding`](crust::swiftui::Binding) to a state field.
//! * Closures that touch `self` (e.g. button actions) run inside `set_state`.
//! * String interpolation uses `{expr}`: `"Hello, {self.name}!"`.

use proc_macro2::{Delimiter, TokenStream};

use crate::common::*;

const SUI: &str = "::crust::swiftui";

#[derive(Clone, Default)]
struct Cx {
    in_closure: bool,
    in_set_state: bool,
    context_shadowed: bool,
    ref_vars: Vec<String>,
    /// Inside a Rust macro call like `format!(...)`: rewrite names but not strings.
    in_macro: bool,
}

#[derive(Default)]
struct Used {
    state: bool,
    ctx: bool,
    widget: bool,
}

pub fn translate(input: TokenStream) -> TokenStream {
    let ts: Vec<TT> = input.into_iter().collect();
    let mut u = Used::default();
    let cx = Cx::default();
    let items = parse_views(&ts, &cx, &mut u);
    let body = single_view(items);

    let mut out = code(&format!(
        "#[allow(unused_imports)] use {SUI}::View as _; #[allow(unused_imports)] use {SUI}::SwiftBoolExt as _; let _ = &context;"
    ));
    if u.state {
        out.extend(code("let __crust_state = context.state_handle();"));
    }
    if u.ctx {
        out.extend(code("let __crust_ctx = context.handle();"));
    }
    if u.widget {
        out.extend(code("let __crust_widget = context.widget();"));
    }
    out.extend(into_widget(body));
    TokenStream::from(brace(out))
}

// ---------------------------------------------------------------------------
// View builders
// ---------------------------------------------------------------------------

enum Item {
    View(TokenStream),
    Stmt(TokenStream),
    If { cond: TokenStream, then: Vec<Item>, otherwise: Option<Vec<Item>> },
    For { var: String, iter: TokenStream, body: Vec<Item> },
}

/// A block of views as a `Vec<Widget>` expression.
fn children(items: Vec<Item>) -> TokenStream {
    let mut body = code("let mut __views: ::std::vec::Vec<::crust::framework::Widget> = ::std::vec::Vec::new();");
    emit_items(items, &mut body);
    body.extend(code("__views"));
    TokenStream::from(brace(body))
}

fn emit_items(items: Vec<Item>, out: &mut TokenStream) {
    for item in items {
        match item {
            Item::View(v) => {
                out.extend(code("__views.push"));
                out.extend([paren(into_widget(v))]);
                out.extend(code(";"));
            }
            Item::Stmt(s) => {
                out.extend(s);
                out.extend(code(";"));
            }
            Item::If { cond, then, otherwise } => {
                out.extend(code("if"));
                out.extend(cond);
                let mut t = TokenStream::new();
                emit_items(then, &mut t);
                out.extend([brace(t)]);
                if let Some(o) = otherwise {
                    let mut e = TokenStream::new();
                    emit_items(o, &mut e);
                    out.extend(code("else"));
                    out.extend([brace(e)]);
                }
            }
            Item::For { var, iter, body } => {
                out.extend(code(&format!("for {var} in")));
                out.extend(iter);
                let mut b = TokenStream::new();
                emit_items(body, &mut b);
                out.extend([brace(b)]);
            }
        }
    }
}

/// One view from a block: the view itself, or a `VStack` of several.
fn single_view(items: Vec<Item>) -> TokenStream {
    if items.len() == 1 {
        if let Item::View(_) = &items[0] {
            if let Some(Item::View(v)) = items.into_iter().next() {
                return v;
            }
            unreachable!();
        }
    }
    let mut out = code(&format!("{SUI}::VStack::new"));
    out.extend([paren(children(items))]);
    out
}

fn parse_views(ts: &[TT], cx: &Cx, u: &mut Used) -> Vec<Item> {
    let mut items = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        if is_punct(ts.get(i), ';') || is_punct(ts.get(i), ',') {
            i += 1;
            continue;
        }
        match ident_str(ts.get(i)).as_deref() {
            Some("let") | Some("var") => {
                let end = statement_end(ts, i);
                items.push(Item::Stmt(seq(&ts[i..end], cx, u)));
                i = end;
            }
            Some("if") => {
                let (item, next) = parse_if(ts, i, cx, u);
                items.push(item);
                i = next;
            }
            Some("ForEach") => {
                let (item, next) = parse_for_each(ts, i, cx, u);
                items.push(item);
                i = next;
            }
            _ => {
                let (view, next) = view_expr(ts, i, cx, u);
                if next == i {
                    items.push(Item::View(compile_error("swift!: expected a view")));
                    break;
                }
                items.push(Item::View(view));
                i = next;
            }
        }
    }
    items
}

fn parse_if(ts: &[TT], i: usize, cx: &Cx, u: &mut Used) -> (Item, usize) {
    let body_at = (i + 1..ts.len()).find(|&k| is_group(ts.get(k), Delimiter::Brace)).unwrap_or(ts.len());
    let cond = expr(&ts[i + 1..body_at], cx, u);
    let then = group_of(ts.get(body_at), Delimiter::Brace)
        .map(|g| parse_views(&g.stream().into_iter().collect::<Vec<_>>(), cx, u))
        .unwrap_or_default();
    let mut next = body_at + 1;
    let mut otherwise = None;
    if is_ident(ts.get(next), "else") {
        if is_ident(ts.get(next + 1), "if") {
            let (item, n) = parse_if(ts, next + 1, cx, u);
            otherwise = Some(vec![item]);
            next = n;
        } else if let Some(g) = group_of(ts.get(next + 1), Delimiter::Brace) {
            otherwise = Some(parse_views(&g.stream().into_iter().collect::<Vec<_>>(), cx, u));
            next += 2;
        }
    }
    (Item::If { cond, then, otherwise }, next)
}

/// `ForEach(items) { item in ... }` / `ForEach(0..<n) { i in ... }`
fn parse_for_each(ts: &[TT], i: usize, cx: &Cx, u: &mut Used) -> (Item, usize) {
    let args = group_of(ts.get(i + 1), Delimiter::Parenthesis).map(|g| parse_args(g.stream())).unwrap_or_default();
    let Some(source) = args.into_iter().find(|a| a.name.is_none()) else {
        return (Item::View(compile_error("ForEach needs a collection")), i + 1);
    };
    let Some(body) = group_of(ts.get(i + 2), Delimiter::Brace) else {
        return (Item::View(compile_error("ForEach needs a `{ item in ... }` body")), i + 2);
    };
    let body: Vec<TT> = body.stream().into_iter().collect();
    let (var, rest) = match (ident_str(body.first()), is_ident(body.get(1), "in")) {
        (Some(v), true) => (v, &body[2..]),
        _ => ("_".to_string(), &body[..]),
    };
    let is_range = source.tokens.windows(2).any(|w| is_punct(w.first(), '.') && is_punct(w.get(1), '.'));
    let iter = if is_range {
        TokenStream::from(paren(expr(&source.tokens, cx, u)))
    } else {
        let mut t = code("&");
        t.extend([paren(expr(&source.tokens, cx, u))]);
        t
    };
    let mut inner = cx.clone();
    inner.ref_vars.push(var.clone());
    let items = parse_views(rest, &inner, u);
    (Item::For { var, iter, body: items }, i + 3)
}

/// Parses one view with its modifier chain. Returns the tokens and the next index.
fn view_expr(ts: &[TT], i: usize, cx: &Cx, u: &mut Used) -> (TokenStream, usize) {
    let (mut acc, mut j) = match ts.get(i) {
        Some(TT::Ident(id)) if id == "Color" && is_punct(ts.get(i + 1), '.') => {
            let color = ident_str(ts.get(i + 2)).unwrap_or_default();
            (code(&format!("{SUI}::ColorView::new({SUI}::SwiftColors::{})", screaming(&color))), i + 3)
        }
        Some(TT::Ident(id)) if is_capitalized(&id.to_string()) => {
            let name = id.to_string();
            let mut j = i + 1;
            let args = match group_of(ts.get(j), Delimiter::Parenthesis) {
                Some(g) => {
                    j += 1;
                    parse_args(g.stream())
                }
                None => Vec::new(),
            };
            let mut trailing = None;
            if let Some(g) = group_of(ts.get(j), Delimiter::Brace) {
                trailing = Some(g.stream().into_iter().collect::<Vec<_>>());
                j += 1;
            }
            let mut labeled = Vec::new();
            while let (Some(label), true, Some(g)) =
                (ident_str(ts.get(j)), is_single_colon(ts, j + 1), group_of(ts.get(j + 2), Delimiter::Brace))
            {
                labeled.push((label, g.stream().into_iter().collect::<Vec<_>>()));
                j += 3;
            }
            (view_ctor(&name, args, trailing, labeled, cx, u), j)
        }
        Some(TT::Group(g)) if g.delimiter() == Delimiter::Parenthesis => {
            let inner: Vec<TT> = g.stream().into_iter().collect();
            (TokenStream::from(paren(expr(&inner, cx, u))), i + 1)
        }
        Some(TT::Ident(_)) => (seq(&ts[i..i + 1], cx, u), i + 1),
        _ => return (TokenStream::new(), i),
    };

    // Modifier chain: `.name(args) { trailing }`
    while is_punct(ts.get(j), '.') && !is_punct(ts.get(j + 1), '.') {
        let Some(name) = ident_str(ts.get(j + 1)) else { break };
        j += 2;
        let args = match group_of(ts.get(j), Delimiter::Parenthesis) {
            Some(g) => {
                j += 1;
                parse_args(g.stream())
            }
            None => Vec::new(),
        };
        let trailing = match group_of(ts.get(j), Delimiter::Brace) {
            Some(g) => {
                j += 1;
                Some(g.stream().into_iter().collect::<Vec<_>>())
            }
            None => None,
        };
        acc = modifier(acc, &name, args, trailing, cx, u);
    }
    (acc, j)
}

fn find_arg<'a>(args: &'a [Arg], name: &str) -> Option<&'a Arg> {
    args.iter().find(|a| a.name.as_deref() == Some(name))
}

fn positional(args: &[Arg], n: usize) -> Option<&Arg> {
    args.iter().filter(|a| a.name.is_none()).nth(n)
}

fn view_ctor(
    name: &str,
    args: Vec<Arg>,
    trailing: Option<Vec<TT>>,
    labeled: Vec<(String, Vec<TT>)>,
    cx: &Cx,
    u: &mut Used,
) -> TokenStream {
    let kids = |tr: &Option<Vec<TT>>, u: &mut Used| children(tr.as_ref().map(|t| parse_views(t, cx, u)).unwrap_or_default());
    let one = |tr: &[TT], u: &mut Used| single_view(parse_views(tr, cx, u));
    let label = |n: &str| labeled.iter().find(|(l, _)| l == n).map(|(_, t)| t.clone());
    let mut out: Vec<TT> = Vec::new();
    let push_call = |out: &mut Vec<TT>, path: &str, a: Vec<TokenStream>| {
        out.extend(code(path));
        out.push(paren(comma_list(a)));
    };

    match name {
        "VStack" | "LazyVStack" | "HStack" | "LazyHStack" | "ZStack" => {
            let ty = name.trim_start_matches("Lazy");
            push_call(&mut out, &format!("{SUI}::{ty}::new"), vec![kids(&trailing, u)]);
            let align_ctx = match ty {
                "VStack" => format!("{SUI}::HorizontalAlignment"),
                "HStack" => format!("{SUI}::VerticalAlignment"),
                _ => "::crust::geometry::Alignment".to_string(),
            };
            if let Some(a) = find_arg(&args, "alignment") {
                out.extend(code(".alignment"));
                out.push(paren(value(&a.tokens, Some(&align_ctx), true, cx, u)));
            }
            if let Some(s) = find_arg(&args, "spacing") {
                out.extend(code(".spacing"));
                out.push(paren(value(&s.tokens, None, true, cx, u)));
            }
        }
        "List" | "Form" => push_call(&mut out, &format!("{SUI}::List::new"), vec![kids(&trailing, u)]),
        "Group" => push_call(&mut out, &format!("{SUI}::Group::new"), vec![kids(&trailing, u)]),
        "Section" => {
            push_call(&mut out, &format!("{SUI}::Section::new"), vec![kids(&trailing, u)]);
            if let Some(h) = positional(&args, 0).or_else(|| find_arg(&args, "header")) {
                out.extend(code(".header"));
                out.push(paren(expr(&h.tokens, cx, u)));
            }
            if let Some(f) = find_arg(&args, "footer") {
                out.extend(code(".footer"));
                out.push(paren(expr(&f.tokens, cx, u)));
            }
        }
        "ScrollView" => {
            push_call(&mut out, &format!("{SUI}::ScrollView::new"), vec![kids(&trailing, u)]);
            if let Some(a) = positional(&args, 0) {
                out.extend(code(".axis"));
                out.push(paren(value(&a.tokens, Some("::crust::geometry::Axis"), false, cx, u)));
            }
        }
        "NavigationStack" | "NavigationView" => {
            let content = trailing.as_deref().map(|t| one(t, u)).unwrap_or_else(|| code(&format!("{SUI}::Group::new(::std::vec::Vec::new())")));
            push_call(&mut out, &format!("{SUI}::NavigationStack::new"), vec![content]);
        }
        "WindowGroup" => {
            let content = trailing.as_deref().map(|t| one(t, u)).unwrap_or_else(|| compile_error("WindowGroup needs content"));
            push_call(&mut out, &format!("{SUI}::WindowGroup::new"), vec![content]);
            if let Some(t) = find_arg(&args, "title").or_else(|| positional(&args, 0)) {
                out.extend(code(".title"));
                out.push(paren(expr(&t.tokens, cx, u)));
            }
        }
        "Text" => {
            let Some(text) = positional(&args, 0) else { return compile_error("Text needs a string") };
            push_call(&mut out, "::crust::widgets::Text::new", vec![expr(&text.tokens, cx, u)]);
        }
        "Button" => {
            let (label_view, action) = if let Some(title) = positional(&args, 0) {
                let Some(tr) = &trailing else { return compile_error("Button(\"title\") needs a `{ action }`") };
                let mut l = code("::crust::widgets::Text::new");
                l.extend([paren(expr(&title.tokens, cx, u))]);
                (l, closure(tr, cx, u))
            } else if let Some(a) = find_arg(&args, "action") {
                let label_tokens = trailing.clone().or_else(|| label("label")).unwrap_or_default();
                (one(&label_tokens, u), action_value(&a.tokens, cx, u))
            } else if let (Some(tr), Some(l)) = (&trailing, label("label")) {
                (one(&l, u), closure(tr, cx, u))
            } else {
                return compile_error("unsupported Button form; use Button(\"title\") { action }");
            };
            push_call(&mut out, &format!("{SUI}::Button::new"), vec![label_view, action]);
        }
        "NavigationLink" => {
            let (label_view, dest) = if let Some(title) = positional(&args, 0) {
                let mut l = code("::crust::widgets::Text::new");
                l.extend([paren(expr(&title.tokens, cx, u))]);
                let dest = match (&trailing, find_arg(&args, "destination")) {
                    (_, Some(d)) => value(&d.tokens, None, false, cx, u),
                    (Some(tr), None) => one(tr, u),
                    _ => return compile_error("NavigationLink needs a destination"),
                };
                (l, dest)
            } else if let Some(d) = find_arg(&args, "destination") {
                let label_tokens = trailing.clone().or_else(|| label("label")).unwrap_or_default();
                (one(&label_tokens, u), value(&d.tokens, None, false, cx, u))
            } else if let (Some(tr), Some(l)) = (&trailing, label("label")) {
                (one(&l, u), one(tr, u))
            } else {
                return compile_error("unsupported NavigationLink form");
            };
            push_call(&mut out, &format!("{SUI}::NavigationLink::new"), vec![label_view, dest]);
        }
        "Toggle" => {
            let Some(is_on) = find_arg(&args, "isOn") else { return compile_error("Toggle needs `isOn:`") };
            let binding = expr(&is_on.tokens, cx, u);
            if let Some(title) = positional(&args, 0) {
                push_call(&mut out, &format!("{SUI}::Toggle::new"), vec![expr(&title.tokens, cx, u), binding]);
            } else {
                let l = trailing.as_deref().map(|t| one(t, u)).unwrap_or_else(|| compile_error("Toggle needs a label"));
                push_call(&mut out, &format!("{SUI}::Toggle::with_label"), vec![l, binding]);
            }
        }
        "TextField" | "SecureField" => {
            let (Some(placeholder), Some(text)) = (positional(&args, 0), find_arg(&args, "text")) else {
                return compile_error("TextField needs a placeholder and `text:`");
            };
            push_call(
                &mut out,
                &format!("{SUI}::TextField::new"),
                vec![expr(&placeholder.tokens, cx, u), expr(&text.tokens, cx, u)],
            );
            if name == "SecureField" {
                out.extend(code(".secure(true)"));
            }
        }
        "Image" => {
            if let Some(n) = find_arg(&args, "systemName") {
                push_call(&mut out, &format!("{SUI}::Image::system_name"), vec![expr(&n.tokens, cx, u)]);
            } else if let Some(n) = positional(&args, 0) {
                push_call(&mut out, &format!("{SUI}::Image::new"), vec![expr(&n.tokens, cx, u)]);
            } else {
                return compile_error("Image needs a name or `systemName:`");
            }
        }
        "Label" => {
            let (Some(title), Some(image)) = (positional(&args, 0), find_arg(&args, "systemImage")) else {
                return compile_error("Label needs a title and `systemImage:`");
            };
            push_call(&mut out, &format!("{SUI}::Label::new"), vec![expr(&title.tokens, cx, u), expr(&image.tokens, cx, u)]);
        }
        "Spacer" => out.extend(code("::crust::widgets::Spacer::new()")),
        "Divider" => out.extend(code(&format!("{SUI}::Divider::new()"))),
        "Circle" | "Rectangle" | "Capsule" | "Ellipse" => out.extend(code(&format!("{SUI}::{name}::new()"))),
        "RoundedRectangle" => {
            let r = find_arg(&args, "cornerRadius").or_else(|| positional(&args, 0));
            let r = r.map(|a| value(&a.tokens, None, true, cx, u)).unwrap_or_else(|| code("8.0"));
            push_call(&mut out, &format!("{SUI}::RoundedRectangle::new"), vec![r]);
        }
        _ => {
            // A user-defined view.
            if args.iter().any(|a| a.name.is_some()) {
                let mut fields = Vec::new();
                for a in &args {
                    let Some(n) = &a.name else { return compile_error(&format!("`{name}`: mix of positional and named arguments")) };
                    let mut f = code(&format!("{}: ::core::convert::Into::into", snake(n)));
                    f.extend([paren(value(&a.tokens, None, false, cx, u))]);
                    fields.push(f);
                }
                out.extend(code(name));
                out.push(brace(comma_list(fields)));
            } else if !args.is_empty() {
                out.extend(code(name));
                let pos = args.iter().map(|a| expr(&a.tokens, cx, u)).collect();
                out.push(paren(comma_list(pos)));
            } else {
                out.extend(code(&format!("{name} {{}}")));
            }
        }
    }
    out.into_iter().collect()
}

/// Translates a modifier call applied to `acc`.
fn modifier(acc: TokenStream, name: &str, args: Vec<Arg>, trailing: Option<Vec<TT>>, cx: &Cx, u: &mut Used) -> TokenStream {
    let mut out = acc;
    let call = |out: &mut TokenStream, method: &str, a: Vec<TokenStream>| {
        out.extend(code(&format!(".{method}")));
        out.extend([paren(comma_list(a))]);
    };
    let colors = format!("{SUI}::SwiftColors");
    let arg0 = positional(&args, 0).map(|a| a.tokens.clone());
    match name {
        "padding" => {
            let first_is_edge = arg0.as_ref().map(|t| is_punct(t.first(), '.')).unwrap_or(false);
            if first_is_edge {
                let edge = value(arg0.as_ref().unwrap(), Some(&format!("{SUI}::Edge")), false, cx, u);
                let amount = positional(&args, 1).map(|a| value(&a.tokens, None, true, cx, u)).unwrap_or_else(|| code("16.0"));
                call(&mut out, "padding_edges", vec![edge, amount]);
            } else {
                let amount = arg0.map(|t| value(&t, None, true, cx, u)).unwrap_or_else(|| code("16.0"));
                call(&mut out, "padding", vec![amount]);
            }
        }
        "frame" => {
            let mut frame = code(&format!("{SUI}::Frame::new()"));
            for a in &args {
                let Some(n) = &a.name else { continue };
                let v = if n == "alignment" {
                    value(&a.tokens, Some("::crust::geometry::Alignment"), false, cx, u)
                } else {
                    value(&a.tokens, None, true, cx, u)
                };
                frame.extend(code(&format!(".{}", snake(n))));
                frame.extend([paren(v)]);
            }
            call(&mut out, "frame", vec![frame]);
        }
        "font" => call(&mut out, "font", vec![value(&arg0.unwrap_or_default(), Some(&format!("{SUI}::Font")), false, cx, u)]),
        "fontWeight" => call(&mut out, "font_weight", vec![value(&arg0.unwrap_or_default(), Some("::crust::text::FontWeight"), false, cx, u)]),
        "bold" => call(&mut out, "bold", vec![]),
        "foregroundColor" | "foregroundStyle" => {
            call(&mut out, "foreground_color", vec![value(&arg0.unwrap_or_default(), Some(&colors), false, cx, u)])
        }
        "background" => call(&mut out, "background", vec![value(&arg0.unwrap_or_default(), Some(&colors), false, cx, u)]),
        "tint" | "accentColor" => call(&mut out, "tint", vec![value(&arg0.unwrap_or_default(), Some(&colors), false, cx, u)]),
        "fill" => call(&mut out, "fill", vec![value(&arg0.unwrap_or_default(), Some(&colors), false, cx, u)]),
        "stroke" => {
            let width = find_arg(&args, "lineWidth").map(|a| value(&a.tokens, None, true, cx, u)).unwrap_or_else(|| code("1.0"));
            call(&mut out, "stroke", vec![value(&arg0.unwrap_or_default(), Some(&colors), false, cx, u), width]);
        }
        "border" => {
            let width = find_arg(&args, "width").map(|a| value(&a.tokens, None, true, cx, u)).unwrap_or_else(|| code("1.0"));
            call(&mut out, "border", vec![value(&arg0.unwrap_or_default(), Some(&colors), false, cx, u), width]);
        }
        "cornerRadius" | "opacity" | "kerning" | "tracking" => call(&mut out, &snake(name), vec![value(&arg0.unwrap_or_default(), None, true, cx, u)]),
        "shadow" => {
            let r = find_arg(&args, "radius").map(|a| value(&a.tokens, None, true, cx, u)).unwrap_or_else(|| code("4.0"));
            call(&mut out, "shadow", vec![r]);
        }
        "buttonStyle" => call(&mut out, "button_style", vec![value(&arg0.unwrap_or_default(), Some(&format!("{SUI}::SwiftButtonStyle")), false, cx, u)]),
        "onTapGesture" => {
            let action = match (&trailing, arg0) {
                (Some(t), _) => closure(t, cx, u),
                (None, Some(a)) => action_value(&a, cx, u),
                _ => return compile_error(".onTapGesture needs an action"),
            };
            call(&mut out, "on_tap_gesture", vec![action]);
        }
        "textFieldStyle" => {
            let mut w = code(&format!("{SUI}::rounded_border"));
            w.extend([paren(out)]);
            return w;
        }
        // Purely cosmetic SwiftUI modifiers with no Crust equivalent yet.
        "listStyle" | "navigationBarTitleDisplayMode" | "imageScale" | "scaledToFit" | "scaledToFill"
        | "aspectRatio" | "labelsHidden" | "autocorrectionDisabled" | "textInputAutocapitalization" => {}
        _ => {
            let a = args.iter().map(|a| value(&a.tokens, None, false, cx, u)).collect();
            call(&mut out, &snake(name), a);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Values and expressions
// ---------------------------------------------------------------------------

/// Translates an argument value: `.member` shorthand (resolved against `ctx`),
/// `$bindings`, closures, nested views and plain expressions.
fn value(ts: &[TT], ctx: Option<&str>, float: bool, cx: &Cx, u: &mut Used) -> TokenStream {
    if float {
        if let Some(f) = int_to_float(ts) {
            return f;
        }
    }
    // `.member` / `.member(args)` shorthand.
    if is_punct(ts.first(), '.') {
        if let Some(member) = ident_str(ts.get(1)) {
            if member == "infinity" {
                return code("f32::INFINITY");
            }
            let Some(ctx) = ctx else {
                return compile_error(&format!("swift!: cannot tell what `.{member}` refers to here; write `Type.{member}`"));
            };
            let mut out = if let Some(g) = group_of(ts.get(2), Delimiter::Parenthesis) {
                // `.system(size: 20, weight: .bold)`
                let args = parse_args(g.stream());
                let mut o = code(&format!("{ctx}::{}", snake(&member)));
                let (first, rest) = args.split_first().map(|(f, r)| (Some(f), r)).unwrap_or((None, &[]));
                o.extend([paren(first.map(|f| value(&f.tokens, None, true, cx, u)).unwrap_or_default())]);
                for a in rest {
                    let n = a.name.clone().unwrap_or_default();
                    let sub_ctx = if n == "weight" { Some("::crust::text::FontWeight") } else { None };
                    o.extend(code(&format!(".{}", snake(&n))));
                    o.extend([paren(value(&a.tokens, sub_ctx, true, cx, u))]);
                }
                o
            } else {
                code(&format!("{ctx}::{}", screaming(&member)))
            };
            let skip = if is_group(ts.get(2), Delimiter::Parenthesis) { 3 } else { 2 };
            out.extend(seq(&ts[skip..], cx, u));
            return out;
        }
    }
    // A closure: `{ ... }`.
    if ts.len() == 1 && is_group(ts.first(), Delimiter::Brace) {
        return action_value(ts, cx, u);
    }
    // A nested view: `DetailView(item: x)`, `Text("hi").bold()`.
    if let Some(name) = ident_str(ts.first()) {
        let is_view_ctor = is_capitalized(&name)
            && name != "Color"
            && (is_group(ts.get(1), Delimiter::Parenthesis) || is_group(ts.get(1), Delimiter::Brace));
        if is_view_ctor {
            let (v, next) = view_expr(ts, 0, cx, u);
            if next == ts.len() {
                return v;
            }
        }
    }
    expr(ts, cx, u)
}

fn action_value(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    match group_of(ts.first(), Delimiter::Brace) {
        Some(g) if ts.len() == 1 => closure(&g.stream().into_iter().collect::<Vec<_>>(), cx, u),
        _ => expr(ts, cx, u),
    }
}

/// `{ stmts }` / `{ value in stmts }` → a `move` closure. Bodies that mention `self`
/// run inside `set_state`, so state changes trigger a rebuild (like `@State`).
fn closure(body: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    let (params, stmts): (Vec<String>, &[TT]) = match (ident_str(body.first()), is_ident(body.get(1), "in")) {
        (Some(p), true) => (vec![p], &body[2..]),
        _ => match (group_of(body.first(), Delimiter::Parenthesis), is_ident(body.get(1), "in")) {
            (Some(g), true) => (
                split_commas(&g.stream().into_iter().collect::<Vec<_>>()).iter().filter_map(|p| ident_str(p.last())).collect(),
                &body[2..],
            ),
            _ => (Vec::new(), body),
        },
    };
    let touches_self = mentions_self(stmts);
    let inner_cx = Cx {
        in_closure: true,
        in_set_state: touches_self,
        context_shadowed: cx.context_shadowed || params.iter().any(|p| p == "context"),
        ref_vars: Vec::new(),
        in_macro: false,
    };
    let mut inner = Used::default();
    let mut body_ts = statements(stmts, &inner_cx, &mut inner);
    if touches_self {
        inner.state = true;
        let mut c = code("|__this|");
        c.extend([brace(body_ts)]);
        let mut call = code("__crust_state.set_state");
        call.extend([paren(c)]);
        call.extend(code(";"));
        body_ts = call;
    }
    u.state |= inner.state;
    u.ctx |= inner.ctx;

    let mut out = TokenStream::new();
    if inner.state {
        out.extend(code("let __crust_state = __crust_state.clone();"));
    }
    if inner.ctx {
        out.extend(code("let __crust_ctx = __crust_ctx.clone();"));
    }
    out.extend(code(&format!("move |{}|", params.join(", "))));
    out.extend([brace(body_ts)]);
    TokenStream::from(brace(out))
}

fn mentions_self(ts: &[TT]) -> bool {
    ts.iter().any(|t| match t {
        TT::Ident(i) => i == "self",
        TT::Group(g) => mentions_self(&g.stream().into_iter().collect::<Vec<_>>()),
        TT::Punct(p) => p.as_char() == '$',
        _ => false,
    })
}

/// Rewrites Swift statements (newline-separated) into `;`-separated Rust statements.
fn statements(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    let mut out = TokenStream::new();
    let mut start = 0;
    while start < ts.len() {
        let end = statement_end(ts, start);
        let stmt = &ts[start..end];
        if !stmt.is_empty() && !is_punct(stmt.first(), ';') {
            out.extend(seq(stmt, cx, u));
            out.extend(code(";"));
        }
        start = if is_punct(ts.get(end), ';') { end + 1 } else { end.max(start + 1) };
    }
    out
}

const NOT_VALUE_END: &[&str] = &["return", "let", "var", "mut", "if", "else", "in", "as", "while", "for", "match", "move"];

/// Finds where a statement starting at `start` ends: at `;`, after the last block of
/// an `if`/`for`/`while`, or where one operand is directly followed by another
/// (a line break in Swift).
fn statement_end(ts: &[TT], start: usize) -> usize {
    if matches!(ident_str(ts.get(start)).as_deref(), Some("if" | "for" | "while")) {
        let mut i = start;
        loop {
            match (i..ts.len()).find(|&k| is_group(ts.get(k), Delimiter::Brace)) {
                Some(b) => i = b + 1,
                None => return ts.len(),
            }
            if !is_ident(ts.get(i), "else") {
                return i;
            }
        }
    }
    let mut i = start;
    while i < ts.len() {
        if is_punct(ts.get(i), ';') {
            return i;
        }
        if i > start {
            let prev_ends = match &ts[i - 1] {
                TT::Ident(id) => !NOT_VALUE_END.contains(&id.to_string().as_str()),
                TT::Literal(_) | TT::Group(_) => true,
                _ => false,
            };
            let cur_starts = match &ts[i] {
                TT::Ident(id) => !matches!(id.to_string().as_str(), "else" | "as" | "in"),
                TT::Literal(_) => true,
                _ => false,
            };
            if prev_ends && cur_starts {
                return i;
            }
        }
        i += 1;
    }
    ts.len()
}

fn expr(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    // Swift's ternary `c ? a : b`.
    let q = (1..ts.len()).find(|&i| is_punct(ts.get(i), '?') && !is_punct(ts.get(i + 1), '.'));
    if let Some(q) = q {
        if let Some(c) = (q + 1..ts.len()).find(|&i| is_single_colon(ts, i)) {
            let mut out = code("if");
            out.extend(seq(&ts[..q], cx, u));
            out.extend([brace(string_branch(&ts[q + 1..c], expr(&ts[q + 1..c], cx, u)))]);
            out.extend(code("else"));
            out.extend([brace(string_branch(&ts[c + 1..], expr(&ts[c + 1..], cx, u)))]);
            return out;
        }
    }
    seq(ts, cx, u)
}

fn seq(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    let mut out: Vec<TT> = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        let t = &ts[i];
        match t {
            // `$self.field` → a Binding that writes back through set_state.
            TT::Punct(p) if p.as_char() == '$' => {
                if is_ident(ts.get(i + 1), "self") {
                    let mut path = Vec::new();
                    let mut j = i + 2;
                    while is_punct(ts.get(j), '.') {
                        let Some(f) = ident_str(ts.get(j + 1)) else { break };
                        path.push(snake(&f));
                        j += 2;
                    }
                    let path = path.join(".");
                    u.state = true;
                    let src = format!(
                        "::crust::swiftui::Binding::new(self.{path}.clone(), {{ let __crust_state = __crust_state.clone(); \
                         move |__v| __crust_state.set_state(|__this| __this.{path} = __v) }})"
                    );
                    out.extend(code(&src));
                    i = j;
                } else if let Some(name) = ident_str(ts.get(i + 1)) {
                    out.extend(code(&format!("{name}.clone()")));
                    i += 2;
                } else {
                    out.push(t.clone());
                    i += 1;
                }
            }
            TT::Ident(id) => {
                let name = id.to_string();
                let next = ts.get(i + 1);
                if is_punct(next, '!') {
                    if let Some(TT::Group(g)) = ts.get(i + 2) {
                        let inner_cx = Cx { in_macro: true, ..cx.clone() };
                        let inner: Vec<TT> = g.stream().into_iter().collect();
                        out.push(t.clone());
                        out.push(next.unwrap().clone());
                        out.push(group(g.delimiter(), seq(&inner, &inner_cx, u)));
                        i += 3;
                        continue;
                    }
                }
                match name.as_str() {
                    "var" => {
                        out.extend(code("let mut"));
                        i += 1;
                        continue;
                    }
                    "nil" => {
                        out.extend(code("::core::option::Option::None"));
                        i += 1;
                        continue;
                    }
                    "Color" if is_punct(next, '.') => {
                        if let Some(member) = ident_str(ts.get(i + 2)) {
                            out.extend(code(&format!("::crust::swiftui::SwiftColors::{}", screaming(&member))));
                            i += 3;
                            continue;
                        }
                    }
                    "context" if cx.in_closure && !cx.context_shadowed => {
                        u.ctx = true;
                        out.extend(code("(&__crust_ctx)"));
                        i += 1;
                        continue;
                    }
                    "self" if cx.in_set_state => {
                        out.extend(code("__this"));
                        i += 1;
                        continue;
                    }
                    "self" | "widget" if !cx.in_closure && is_punct(next, '.') => {
                        if name == "widget" {
                            u.widget = true;
                            out.extend(code("__crust_widget"));
                        } else {
                            out.push(t.clone());
                        }
                        i = field_chain(ts, i + 1, cx, u, &mut out, true);
                        continue;
                    }
                    n if cx.ref_vars.iter().any(|v| v == n) && is_punct(next, '.') => {
                        out.push(t.clone());
                        i = field_chain(ts, i + 1, cx, u, &mut out, true);
                        continue;
                    }
                    _ => {}
                }
                if is_capitalized(&name) && is_punct(next, '.') && !is_punct(ts.get(i + 2), '.') {
                    if let Some(member) = ident_str(ts.get(i + 2)) {
                        if !is_group(ts.get(i + 3), Delimiter::Parenthesis) {
                            out.extend(code(&format!("{name}::{}", screaming(&member))));
                            i += 3;
                            continue;
                        }
                    }
                }
                if is_capitalized(&name) && is_group(next, Delimiter::Parenthesis) {
                    let (v, n) = view_expr(ts, i, cx, u);
                    out.extend(v);
                    i = n;
                    continue;
                }
                out.push(t.clone());
                i += 1;
            }
            TT::Punct(p) if p.as_char() == '.' => {
                // Swift ranges: `a..<b` → `a..b`, `a...b` → `a..=b`.
                if is_punct(ts.get(i + 1), '.') {
                    if is_punct(ts.get(i + 2), '<') {
                        out.extend(code(".."));
                        i += 3;
                    } else if is_punct(ts.get(i + 2), '.') {
                        out.extend(code("..="));
                        i += 3;
                    } else {
                        out.extend(code(".."));
                        i += 2;
                    }
                    continue;
                }
                match ident_str(ts.get(i + 1)) {
                    Some(member) => i = member_access(ts, i, &member, cx, u, &mut out),
                    None => {
                        out.push(t.clone());
                        i += 1;
                    }
                }
            }
            TT::Group(g) => {
                let inner: Vec<TT> = g.stream().into_iter().collect();
                let rewritten = match g.delimiter() {
                    Delimiter::Brace => statements_or_expr(&inner, cx, u),
                    _ => expr(&inner, cx, u),
                };
                out.push(group(g.delimiter(), rewritten));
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

/// Brace blocks inside expressions: `if c { a } else { b }` bodies keep their value.
fn statements_or_expr(ts: &[TT], cx: &Cx, u: &mut Used) -> TokenStream {
    if statement_end(ts, 0) >= ts.len() {
        expr(ts, cx, u)
    } else {
        statements(ts, cx, u)
    }
}

fn member_access(ts: &[TT], i: usize, member: &str, cx: &Cx, u: &mut Used, out: &mut Vec<TT>) -> usize {
    let call = group_of(ts.get(i + 2), Delimiter::Parenthesis);
    let after_self = matches!(out.last(), Some(TT::Ident(id)) if id == "self" || id == "__this");
    let mapped = match (member, call.is_some()) {
        ("count", false) if !after_self => Some(".len()"),
        ("isEmpty", false) => Some(".is_empty()"),
        ("removeAll", true) => Some(".clear()"),
        _ => None,
    };
    if let Some(m) = mapped {
        out.extend(code(m));
        return i + if call.is_some() { 3 } else { 2 };
    }
    let method = match member {
        "append" => "push".to_string(),
        "opacity" if call.is_some() => "with_opacity".to_string(),
        other => snake(other),
    };
    out.extend(code(&format!(".{method}")));
    match call {
        Some(g) => {
            // Swift argument labels are dropped: `list.remove(at: i)` → `list.remove(i)`.
            let args = parse_args(g.stream()).into_iter().map(|a| expr(&a.tokens, cx, u)).collect();
            out.push(paren(comma_list(args)));
            i + 3
        }
        None => i + 2,
    }
}

/// Copies `.a.b[0]` after `self`/`widget`/a loop variable, cloning the final field value.
fn field_chain(ts: &[TT], mut i: usize, cx: &Cx, u: &mut Used, out: &mut Vec<TT>, clone: bool) -> usize {
    let mut fields = 0;
    loop {
        if is_punct(ts.get(i), '.') && !is_punct(ts.get(i + 1), '.') {
            let Some(name) = ident_str(ts.get(i + 1)) else { break };
            if is_group(ts.get(i + 2), Delimiter::Parenthesis) || matches!(name.as_str(), "count" | "isEmpty") && fields > 0 {
                return i;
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
        || (is_punct(ts.get(i + 1), '=') && matches!(ts.get(i), Some(TT::Punct(p)) if p.spacing() == proc_macro2::Spacing::Joint));
    if clone && fields > 0 && !assigned {
        out.extend(code(".clone()"));
    }
    i
}

/// `"Hello, {self.name}!"` → `format!("Hello, {}!", self.name.clone())`.
fn string_literal(lit: &proc_macro2::Literal, cx: &Cx, u: &mut Used) -> Option<TokenStream> {
    let value = string_value(lit)?;
    if !value.contains('{') {
        return None;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut depth = 0;
            let mut j = i;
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
            pieces.push(Piece::Expr(chars[i + 1..j.min(chars.len())].iter().collect()));
            i = j + 1;
        } else {
            text.push(chars[i]);
            i += 1;
        }
    }
    pieces.push(Piece::Text(text));
    Some(format_pieces(pieces, |ts| {
        let v: Vec<TT> = ts.into_iter().collect();
        expr(&v, cx, u)
    }))
}
