//! [`FutureBuilder`]: builds UI from the state of an asynchronous value.

use std::rc::Rc;

use crate::framework::{BuildContext, IntoWidget, StatelessWidget, Widget};
use crate::runtime::{AsyncSnapshot, ConnectionState, Task};

/// Anything that can stand in for the `future:` argument: a [`Task`], an
/// `Option<Task>` (nothing yet), or a reference to one.
pub trait IntoTask<T> {
    fn into_task(self) -> Option<Task<T>>;
}

impl<T> IntoTask<T> for Task<T> {
    fn into_task(self) -> Option<Task<T>> {
        Some(self)
    }
}

impl<T> IntoTask<T> for Option<Task<T>> {
    fn into_task(self) -> Option<Task<T>> {
        self
    }
}

impl<T> IntoTask<T> for &Task<T> {
    fn into_task(self) -> Option<Task<T>> {
        Some(self.clone())
    }
}

impl<T> IntoTask<T> for &Option<Task<T>> {
    fn into_task(self) -> Option<Task<T>> {
        self.clone()
    }
}

/// Rebuilds when a [`Task`] finishes, like Flutter's `FutureBuilder`.
///
/// ```ignore
/// FutureBuilder::new(self.users.clone(), |context, snapshot| {
///     if snapshot.has_error {
///         return Text::new(format!("Error: {}", snapshot.error.clone().unwrap())).into_widget();
///     }
///     match &snapshot.data {
///         Some(users) => ListView::new(...).into_widget(),
///         None => CircularProgressIndicator::new().into_widget(),
///     }
/// })
/// ```
///
/// Create the [`Task`] once (in `init_state` or an event handler) and keep it in
/// your state — building it inside `build` would start it again on every frame.
pub struct FutureBuilder<T: Clone + 'static> {
    future: Option<Task<T>>,
    initial_data: Option<T>,
    builder: SnapshotBuilder<T>,
}

/// Builds a widget from the latest [`AsyncSnapshot`].
type SnapshotBuilder<T> = Rc<dyn Fn(&mut BuildContext, &AsyncSnapshot<T>) -> Widget>;

impl<T: Clone + 'static> FutureBuilder<T> {
    pub fn new<F, W, M>(future: impl IntoTask<T>, builder: F) -> Self
    where
        F: Fn(&mut BuildContext, &AsyncSnapshot<T>) -> W + 'static,
        W: IntoWidget<M>,
    {
        FutureBuilder {
            future: future.into_task(),
            initial_data: None,
            builder: Rc::new(move |cx, snapshot| builder(cx, snapshot).into_widget()),
        }
    }

    /// Shown before the task completes (`initialData`).
    pub fn initial_data(mut self, data: T) -> Self {
        self.initial_data = Some(data);
        self
    }

    /// Replaces the task being watched.
    pub fn future(mut self, future: impl IntoTask<T>) -> Self {
        self.future = future.into_task();
        self
    }
}

impl<T: Clone + 'static> StatelessWidget for FutureBuilder<T> {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let snapshot = match &self.future {
            Some(task) => {
                let snapshot = task.snapshot();
                match (&snapshot.data, &self.initial_data) {
                    // While waiting, `initial_data` is what the builder sees.
                    (None, Some(initial)) if !snapshot.has_error => {
                        AsyncSnapshot::with_data(snapshot.connection_state, initial.clone())
                    }
                    _ => snapshot,
                }
            }
            None => match &self.initial_data {
                Some(initial) => AsyncSnapshot::with_data(ConnectionState::None, initial.clone()),
                None => AsyncSnapshot::nothing(),
            },
        };
        (self.builder)(context, &snapshot)
    }
}
