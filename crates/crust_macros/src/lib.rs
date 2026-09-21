//! Syntax front-ends for Crust.
//!
//! * [`flutter!`] — write widget trees in Flutter/Dart syntax.
//! * [`swift!`] — write views in SwiftUI syntax.
//!
//! Both expand to ordinary Crust builder calls at compile time, so there is no
//! runtime cost and everything stays type-checked.

use proc_macro::TokenStream;

mod common;
mod fonts;
mod flutter;
mod swift;

/// Flutter-style widget syntax. Use inside `build`; the context parameter must be named `context`.
///
/// ```ignore
/// fn build(&self, context: &mut StateContext<Self>) -> Widget {
///     flutter! {
///         Scaffold(
///             appBar: AppBar(title: Text(widget.title)),
///             body: Center(child: Text("Pushed ${self.counter} times")),
///             floatingActionButton: FloatingActionButton(
///                 onPressed: () => setState(() { self.counter++; }),
///                 child: Icon(Icons.add),
///             ),
///         )
///     }
/// }
/// ```
#[proc_macro]
pub fn flutter(input: TokenStream) -> TokenStream {
    flutter::translate(input.into()).into()
}

/// SwiftUI-style view syntax. Use inside `build`; the context parameter must be named `context`.
///
/// ```ignore
/// swift! {
///     VStack(spacing: 12) {
///         Text("Count: {self.count}").font(.largeTitle)
///         Button("Increment") { self.count += 1 }
///     }
///     .padding()
/// }
/// ```
#[proc_macro]
pub fn swift(input: TokenStream) -> TokenStream {
    swift::translate(input.into()).into()
}

/// Marks the app entry point. On Android it also emits the `android_main`
/// function that the OS calls, so the same `main` works everywhere:
///
/// ```ignore
/// #[crust::main]
/// fn main() {
///     run_app(MyApp);
/// }
/// ```
#[proc_macro_attribute]
pub fn main(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let item: proc_macro2::TokenStream = item.into();
    let tokens: Vec<proc_macro2::TokenTree> = item.into_iter().collect();
    let name = tokens
        .iter()
        .skip_while(|t| !matches!(t, proc_macro2::TokenTree::Ident(i) if i == "fn"))
        .nth(1)
        .map(|t| t.to_string())
        .unwrap_or_else(|| "main".into());

    // Put font registration at the start of the function body.
    let body_at = tokens.iter().rposition(|t| matches!(t, proc_macro2::TokenTree::Group(g) if g.delimiter() == proc_macro2::Delimiter::Brace));
    let mut out = proc_macro2::TokenStream::new();
    for (i, t) in tokens.iter().enumerate() {
        match (Some(i) == body_at, t) {
            (true, proc_macro2::TokenTree::Group(g)) => {
                let mut body = fonts::registration();
                body.extend(g.stream());
                out.extend([proc_macro2::TokenTree::Group(proc_macro2::Group::new(proc_macro2::Delimiter::Brace, body))]);
            }
            _ => out.extend([t.clone()]),
        }
    }
    // Each platform starts an app its own way: Android calls `android_main`,
    // a browser calls the exported start function when the page loads.
    let shim = format!(
        "#[cfg(target_os = \"android\")] #[no_mangle] fn android_main(app: ::crust::android::AndroidApp) {{          ::crust::android::set_app(app); {name}(); }}          #[cfg(target_family = \"wasm\")] #[::crust::wasm_bindgen::prelude::wasm_bindgen(start, wasm_bindgen = ::crust::wasm_bindgen)] pub fn crust_web_main() {{ ::crust::web::start(); {name}(); }}"
    );
    out.extend(shim.parse::<proc_macro2::TokenStream>().expect("valid platform shim"));
    out.into()
}
