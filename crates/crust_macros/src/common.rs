//! Token utilities shared by the Flutter and SwiftUI translators.

use proc_macro2::{Delimiter, Group, Literal, Punct, Spacing, TokenStream, TokenTree};

pub type TT = TokenTree;

/// Parses Rust source into tokens (used for fixed snippets of generated code).
pub fn code(src: &str) -> TokenStream {
    src.parse().unwrap_or_else(|_| panic!("crust_macros: bad generated code: {src}"))
}

pub fn group(delim: Delimiter, inner: TokenStream) -> TT {
    TT::Group(Group::new(delim, inner))
}

pub fn paren(inner: TokenStream) -> TT {
    group(Delimiter::Parenthesis, inner)
}

pub fn brace(inner: TokenStream) -> TT {
    group(Delimiter::Brace, inner)
}

pub fn compile_error(msg: &str) -> TokenStream {
    let lit = Literal::string(msg);
    let mut ts = code("::core::compile_error!");
    ts.extend([paren(TokenStream::from(TT::Literal(lit)))]);
    ts
}

pub fn is_punct(t: Option<&TT>, c: char) -> bool {
    matches!(t, Some(TT::Punct(p)) if p.as_char() == c)
}

pub fn is_joint_punct(t: Option<&TT>, c: char) -> bool {
    matches!(t, Some(TT::Punct(p)) if p.as_char() == c && p.spacing() == Spacing::Joint)
}

pub fn is_ident(t: Option<&TT>, name: &str) -> bool {
    matches!(t, Some(TT::Ident(i)) if i == name)
}

pub fn ident_str(t: Option<&TT>) -> Option<String> {
    match t {
        Some(TT::Ident(i)) => Some(i.to_string()),
        _ => None,
    }
}

pub fn group_of(t: Option<&TT>, delim: Delimiter) -> Option<&Group> {
    match t {
        Some(TT::Group(g)) if g.delimiter() == delim => Some(g),
        _ => None,
    }
}

pub fn is_group(t: Option<&TT>, delim: Delimiter) -> bool {
    group_of(t, delim).is_some()
}

/// `=>` (a joint `=` followed by `>`).
pub fn is_fat_arrow(ts: &[TT], i: usize) -> bool {
    is_joint_punct(ts.get(i), '=') && is_punct(ts.get(i + 1), '>')
}

/// A single `:` that is not part of a `::` path separator.
pub fn is_single_colon(ts: &[TT], i: usize) -> bool {
    is_punct(ts.get(i), ':')
        && !is_joint_punct(ts.get(i), ':')
        && !(i > 0 && is_joint_punct(ts.get(i - 1), ':'))
}

pub fn is_capitalized(name: &str) -> bool {
    name.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false)
}

/// Splits a token list on top-level commas (groups are single tokens, so no nesting issues).
pub fn split_commas(ts: &[TT]) -> Vec<Vec<TT>> {
    let mut out = vec![Vec::new()];
    for t in ts {
        if is_punct(Some(t), ',') {
            out.push(Vec::new());
        } else {
            out.last_mut().unwrap().push(t.clone());
        }
    }
    if out.last().map(|v| v.is_empty()).unwrap_or(false) {
        out.pop();
    }
    out
}

/// A call argument: `name: value` or a positional `value`.
pub struct Arg {
    pub name: Option<String>,
    pub tokens: Vec<TT>,
}

pub fn parse_args(stream: TokenStream) -> Vec<Arg> {
    let ts: Vec<TT> = stream.into_iter().collect();
    split_commas(&ts)
        .into_iter()
        .map(|part| {
            if part.len() >= 2 && matches!(part[0], TT::Ident(_)) && is_single_colon(&part, 1) {
                Arg { name: ident_str(part.first()), tokens: part[2..].to_vec() }
            } else {
                Arg { name: None, tokens: part }
            }
        })
        .collect()
}

/// Rust keywords that can appear as Dart field or method names (`e.type`).
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "become", "box", "break", "const", "continue", "crate", "do", "dyn", "else", "enum",
    "extern", "false", "final", "fn", "for", "if", "impl", "in", "let", "loop", "macro", "match", "mod", "move",
    "mut", "override", "priv", "pub", "ref", "return", "static", "struct", "super", "trait", "true", "type",
    "typeof", "union", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// `camelCase` / `PascalCase` → `snake_case`, escaping Rust keywords
/// (`type` → `r#type`). Acronyms stay together: `fromLTRB` → `from_ltrb`.
pub fn snake(name: &str) -> String {
    let out = raw_snake(name);
    if KEYWORDS.contains(&out.as_str()) {
        // `self`, `Self` and `crate` cannot be raw identifiers.
        if !matches!(out.as_str(), "self" | "Self" | "crate" | "super") {
            return format!("r#{out}");
        }
    }
    out
}

fn raw_snake(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            let prev = if i > 0 { Some(chars[i - 1]) } else { None };
            let next = chars.get(i + 1).copied();
            let boundary = match prev {
                Some(p) if p.is_ascii_lowercase() || p.is_ascii_digit() => true,
                Some(p) if p.is_ascii_uppercase() => next.map(|n| n.is_ascii_lowercase()).unwrap_or(false),
                _ => false,
            };
            if boundary && !out.ends_with('_') {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `deepPurple` → `DEEP_PURPLE`, `arrow_back` → `ARROW_BACK`.
pub fn screaming(name: &str) -> String {
    raw_snake(name).to_ascii_uppercase()
}

/// If `ts` is a lone integer literal (optionally negated), returns it as a float literal.
pub fn int_to_float(ts: &[TT]) -> Option<TokenStream> {
    let (neg, lit) = match ts {
        [TT::Literal(l)] => (false, l),
        [TT::Punct(p), TT::Literal(l)] if p.as_char() == '-' => (true, l),
        _ => return None,
    };
    let text = lit.to_string();
    let is_plain_int = !text.is_empty()
        && text.chars().all(|c| c.is_ascii_digit() || c == '_')
        && !text.starts_with("0x");
    if !is_plain_int {
        return None;
    }
    let src = format!("{}{}.0", if neg { "-" } else { "" }, text.replace('_', ""));
    Some(code(&src))
}

/// The unescaped value of a (non-raw) string literal token.
pub fn string_value(lit: &Literal) -> Option<String> {
    let text = lit.to_string();
    if !text.starts_with('"') {
        return None;
    }
    syn::parse_str::<syn::LitStr>(&text).ok().map(|l| l.value())
}

/// One piece of an interpolated string.
pub enum Piece {
    Text(String),
    Expr(String),
}

/// Builds `::std::format!(fmt, args...)` from pieces, rewriting each expression with `rewrite`.
pub fn format_pieces(pieces: Vec<Piece>, mut rewrite: impl FnMut(TokenStream) -> TokenStream) -> TokenStream {
    let mut fmt = String::new();
    let mut args = TokenStream::new();
    for piece in pieces {
        match piece {
            Piece::Text(t) => fmt.push_str(&t.replace('{', "{{").replace('}', "}}")),
            Piece::Expr(e) => {
                fmt.push_str("{}");
                let ts = match e.parse::<TokenStream>() {
                    Ok(ts) => rewrite(ts),
                    Err(_) => compile_error(&format!("invalid expression in string interpolation: {e}")),
                };
                args.extend(code(","));
                args.extend([paren(ts)]);
            }
        }
    }
    let mut inner = TokenStream::from(TT::Literal(Literal::string(&fmt)));
    inner.extend(args);
    let mut out = code("::std::format!");
    out.extend([paren(inner)]);
    out
}

pub fn into_widget(expr: TokenStream) -> TokenStream {
    let mut out = code("::crust::framework::IntoWidget::into_widget");
    out.extend([paren(expr)]);
    out
}

/// Joins token streams with commas.
pub fn comma_list(items: Vec<TokenStream>) -> TokenStream {
    let mut out = TokenStream::new();
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            out.extend([TT::Punct(Punct::new(',', Spacing::Alone))]);
        }
        out.extend(item);
    }
    out
}

/// Whether `ts` is a single string literal.
pub fn is_string_literal(ts: &[TT]) -> bool {
    matches!(ts, [TT::Literal(l)] if l.to_string().starts_with('"'))
}

/// Wraps a translated ternary branch in `String::from` when it came from a string
/// literal, so `c ? "a" : "b {x}"` has one type.
pub fn string_branch(src: &[TT], translated: TokenStream) -> TokenStream {
    if is_string_literal(src) {
        let mut out = code("::std::string::String::from");
        out.extend([paren(translated)]);
        out
    } else {
        translated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_become_raw_identifiers() {
        assert_eq!(snake("type"), "r#type");
        assert_eq!(snake("match"), "r#match");
        assert_eq!(snake("value"), "value");
        assert_eq!(screaming("type"), "TYPE");
    }

    #[test]
    fn snake_case() {
        assert_eq!(snake("mainAxisAlignment"), "main_axis_alignment");
        assert_eq!(snake("useMaterial3"), "use_material3");
        assert_eq!(snake("fromLTRB"), "from_ltrb");
        assert_eq!(snake("headlineMedium"), "headline_medium");
        assert_eq!(snake("arrow_back"), "arrow_back");
        assert_eq!(screaming("deepPurple"), "DEEP_PURPLE");
        assert_eq!(screaming("w500"), "W500");
        assert_eq!(screaming("spaceBetween"), "SPACE_BETWEEN");
    }
}
