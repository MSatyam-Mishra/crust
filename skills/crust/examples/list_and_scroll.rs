//! A long list, driven both by the finger and from code.
//!
//! `ListView::builder` is virtualized: only the rows inside the viewport (plus
//! a little either side) are ever built, so the item count can be enormous. A
//! `ScrollController` is how code reads the scroll position and moves it.

use crust::material::*;
use crust::time::Duration;

#[crust::main]
fn main() {
    run_app(App);
}

struct App;

impl StatelessWidget for App {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().title("Rows").home(RowsPage).into_widget()
    }
}

struct RowsPage;

struct RowsPageState {
    /// Made once and kept: it outlives every rebuild of the tree.
    scroll: ScrollController,
    selected: Option<usize>,
}

impl StatefulWidget for RowsPage {
    type State = RowsPageState;

    fn create_state(&self) -> RowsPageState {
        RowsPageState { scroll: ScrollController::new(), selected: None }
    }
}

impl State for RowsPageState {
    type Widget = RowsPage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let selected = self.selected;
        // A row's tap handler runs outside `build`, so it needs a handle
        // rather than `context`.
        let choose = context.set_state_with(|state: &mut RowsPageState, index: usize| {
            state.selected = Some(index);
        });

        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new(match selected {
                Some(index) => format!("Item {index}"),
                None => "5000 items".to_string(),
            })))
            .body(
                ListView::builder(5000, move |_context, index| {
                    let choose = choose.clone();
                    ListTile::new()
                        .leading(Icon::new(if selected == Some(index) { Icons::CHECK } else { Icons::HOME }))
                        .title(Text::new(format!("Item number {index}")))
                        .subtitle(Text::new("A second line, long enough to be worth wrapping."))
                        .on_tap(move || choose(index))
                })
                // Every row is the same height, so say so: the scroll extent is
                // then exact from the first frame, with nothing to measure.
                .item_extent(72.0)
                .controller(self.scroll.clone()),
            )
            .floating_action_button(
                FloatingActionButton::new(Icon::new(Icons::ADD)).tooltip("To the end").on_pressed({
                    let scroll = self.scroll.clone();
                    move || {
                        let end = scroll.max_scroll_extent();
                        scroll.animate_to(end, Duration::from_millis(400), Curves::EASE_OUT);
                    }
                }),
            )
            .into_widget()
    }
}
