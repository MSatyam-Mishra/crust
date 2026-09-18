//! Syntax front-ends for Crust.
//!
//! * [`flutter!`] — write widget trees in Flutter/Dart syntax.
//! * [`swift!`] — write views in SwiftUI syntax.
//!
//! Both expand to ordinary Crust builder calls at compile time, so there is no
//! runtime cost and everything stays type-checked.

use proc_macro::TokenStream;

mod common;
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
