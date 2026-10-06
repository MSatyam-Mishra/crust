//! Async support: Dart-style `async`/`await` on the UI thread.
//!
//! Crust runs futures on the UI thread with a small single-threaded executor,
//! like Dart's event loop. Blocking work (network I/O, file dialogs, decoding
//! images) runs on background threads and completes a future when done:
//!
//! ```ignore
//! ElevatedButton::new(Text::new("Load")).on_pressed({
//!     let state = context.state_handle();
//!     move || {
//!         let state = state.clone();
//!         crust::spawn(async move {
//!             let users = Http::new().get("https://example.com/users").await;
//!             state.set_state(|s| s.users = users.ok().map(|r| r.data));
//!         });
//!     }
//! })
//! ```
//!
//! * [`spawn`] runs a future on the UI thread (Dart's unawaited `Future`).
//! * [`compute`] runs a closure on a background thread and awaits its result
//!   (Flutter's `compute`).
//! * [`delayed`] completes after a duration (`Future.delayed`).
//! * [`Task`] is a shared, clonable handle to a future's result, for
//!   [`FutureBuilder`](crate::widgets::FutureBuilder).

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::ThreadId;
use std::time::Duration;
use web_time::Instant;

use crate::framework::mark_needs_build;

type LocalFuture = Pin<Box<dyn Future<Output = ()>>>;

/// Futures that are ready to be polled again. Wakers may be called from any
/// thread, so this queue is shared; the futures themselves stay on the UI thread.
struct ReadyQueue {
    ready: Mutex<Vec<(ThreadId, u64)>>,
    /// Signalled whenever a task is woken (used by [`block_on`] and tests).
    signal: Condvar,
}

fn queue() -> &'static ReadyQueue {
    static QUEUE: OnceLock<ReadyQueue> = OnceLock::new();
    QUEUE.get_or_init(|| ReadyQueue { ready: Mutex::new(Vec::new()), signal: Condvar::new() })
}

/// Wakes the UI event loop so it polls ready futures (set by the window runner).
static EVENT_LOOP_WAKER: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

pub(crate) fn set_event_loop_waker(wake: impl Fn() + Send + Sync + 'static) {
    let _ = EVENT_LOOP_WAKER.set(Box::new(wake));
}

pub(crate) fn wake_event_loop() {
    if let Some(wake) = EVENT_LOOP_WAKER.get() {
        wake();
    }
}

struct TaskWaker {
    id: u64,
    /// The UI thread that owns the future.
    thread: ThreadId,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        let q = queue();
        q.ready.lock().unwrap().push((self.thread, self.id));
        q.signal.notify_all();
        wake_event_loop();
    }
}

thread_local! {
    static TASKS: RefCell<HashMap<u64, LocalFuture>> = RefCell::new(HashMap::new());
}

static NEXT_TASK: AtomicU64 = AtomicU64::new(1);

/// Runs `future` on the UI thread, like calling an `async` function in Dart
/// without awaiting it. Call it from the UI thread (event handlers, `init_state`, ...).
pub fn spawn(future: impl Future<Output = ()> + 'static) {
    let id = NEXT_TASK.fetch_add(1, Ordering::Relaxed);
    TASKS.with(|t| t.borrow_mut().insert(id, Box::pin(future)));
    // Poll it on the next turn of the event loop, not re-entrantly.
    Arc::new(TaskWaker { id, thread: std::thread::current().id() }).wake();
}

/// Removes and returns the woken task ids that belong to this thread.
fn take_ready() -> Vec<u64> {
    let me = std::thread::current().id();
    let mut ready = queue().ready.lock().unwrap();
    let mut mine = Vec::new();
    ready.retain(|(thread, id)| {
        if *thread == me {
            mine.push(*id);
            false
        } else {
            true
        }
    });
    mine
}

/// Polls every future that has been woken. Returns whether any future was polled.
/// Completes the timers that are due. On a platform with threads a timer
/// thread does this; in a browser the frame loop does.
#[cfg(target_family = "wasm")]
pub(crate) fn poll_timers() {
    let due: Vec<Sender<()>> = {
        let mut timers = timer_thread().lock().unwrap();
        let now = Instant::now();
        let (due, waiting): (Vec<_>, Vec<_>) = timers.drain(..).partition(|(at, _)| *at <= now);
        *timers = waiting;
        due.into_iter().map(|(_, tx)| tx).collect()
    };
    for tx in due {
        tx.send(());
    }
}

pub(crate) fn poll_ready() -> bool {
    let mut polled = false;
    loop {
        let ready = take_ready();
        if ready.is_empty() {
            return polled;
        }
        for id in ready {
            // Take the future out while polling, so it may spawn other tasks.
            let Some(mut future) = TASKS.with(|t| t.borrow_mut().remove(&id)) else { continue };
            polled = true;
            let waker = Waker::from(Arc::new(TaskWaker { id, thread: std::thread::current().id() }));
            let mut cx = Context::from_waker(&waker);
            if future.as_mut().poll(&mut cx).is_pending() {
                TASKS.with(|t| t.borrow_mut().insert(id, future));
            }
        }
    }
}

/// Number of futures that have not completed yet.
pub(crate) fn pending_tasks() -> usize {
    TASKS.with(|t| t.borrow().len())
}

/// Blocks until a task is woken or `timeout` passes (tests and [`block_on`]).
pub(crate) fn wait_for_wake(timeout: Duration) {
    let me = std::thread::current().id();
    let q = queue();
    let guard = q.ready.lock().unwrap();
    if !guard.iter().any(|(thread, _)| *thread == me) {
        let _ = q.signal.wait_timeout(guard, timeout);
    }
}

/// Runs a future to completion on the current thread, driving other spawned
/// futures too. Useful in tests and command-line tools; never call it from
/// inside a running app (it would freeze the UI).
pub fn block_on<T: 'static>(future: impl Future<Output = T> + 'static) -> T {
    let result = Rc::new(RefCell::new(None));
    let slot = result.clone();
    spawn(async move {
        *slot.borrow_mut() = Some(future.await);
    });
    loop {
        poll_ready();
        if let Some(v) = result.borrow_mut().take() {
            return v;
        }
        wait_for_wake(Duration::from_millis(50));
    }
}

// ---------------------------------------------------------------------------
// Animation frames
// ---------------------------------------------------------------------------

thread_local! {
    static ANIMATION_REQUESTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn clock_start() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// Asks for another frame soon (~60 fps). Call it while painting something
/// that moves, such as a spinner; stop calling it and frames stop.
pub fn request_animation_frame() {
    ANIMATION_REQUESTED.with(|f| f.set(true));
}

pub(crate) fn take_animation_request() -> bool {
    ANIMATION_REQUESTED.with(|f| f.replace(false))
}

/// Seconds since the app started, for time-based animations.
pub fn animation_time() -> f32 {
    clock_start().elapsed().as_secs_f32()
}

// ---------------------------------------------------------------------------
// One-shot completion shared between threads
// ---------------------------------------------------------------------------

struct Shared<T> {
    value: Option<T>,
    waker: Option<Waker>,
    done: bool,
}

/// The receiving half of a value produced on another thread.
pub(crate) struct Receiver<T> {
    shared: Arc<Mutex<Shared<T>>>,
}

/// The sending half: call [`Sender::send`] once from any thread.
pub(crate) struct Sender<T> {
    shared: Arc<Mutex<Shared<T>>>,
}

pub(crate) fn oneshot<T>() -> (Sender<T>, Receiver<T>) {
    let shared = Arc::new(Mutex::new(Shared { value: None, waker: None, done: false }));
    (Sender { shared: shared.clone() }, Receiver { shared })
}

impl<T> Sender<T> {
    pub fn send(self, value: T) {
        let waker = {
            let mut s = self.shared.lock().unwrap();
            s.value = Some(value);
            s.done = true;
            s.waker.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let waker = {
            let mut s = self.shared.lock().unwrap();
            s.done = true;
            s.waker.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    }
}

impl<T> Future for Receiver<T> {
    /// `None` if the sender was dropped without sending (e.g. the worker panicked).
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut s = self.shared.lock().unwrap();
        if let Some(v) = s.value.take() {
            return Poll::Ready(Some(v));
        }
        if s.done {
            return Poll::Ready(None);
        }
        s.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

// ---------------------------------------------------------------------------
// Progress channel: many progress events, then one result
// ---------------------------------------------------------------------------

struct ChannelState<P, T> {
    events: Vec<P>,
    result: Option<T>,
    closed: bool,
    waker: Option<Waker>,
}

/// Receives progress events and a final result from a background thread.
pub(crate) struct ProgressReceiver<P, T> {
    shared: Arc<Mutex<ChannelState<P, T>>>,
}

/// Sends progress events and then the result, from any thread.
pub(crate) struct ProgressSender<P, T> {
    shared: Arc<Mutex<ChannelState<P, T>>>,
}

pub(crate) fn progress_channel<P, T>() -> (ProgressSender<P, T>, ProgressReceiver<P, T>) {
    let shared = Arc::new(Mutex::new(ChannelState { events: Vec::new(), result: None, closed: false, waker: None }));
    (ProgressSender { shared: shared.clone() }, ProgressReceiver { shared })
}

impl<P, T> ProgressSender<P, T> {
    fn wake(&self, f: impl FnOnce(&mut ChannelState<P, T>)) {
        let waker = {
            let mut s = self.shared.lock().unwrap();
            f(&mut s);
            s.waker.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    }

    pub fn progress(&self, event: P) {
        self.wake(|s| s.events.push(event));
    }

    pub fn finish(self, result: T) {
        self.wake(|s| {
            s.result = Some(result);
            s.closed = true;
        });
    }
}

impl<P, T> Drop for ProgressSender<P, T> {
    fn drop(&mut self) {
        self.wake(|s| s.closed = true);
    }
}

/// What a [`ProgressReceiver`] produced.
pub(crate) enum ProgressEvent<P, T> {
    Progress(Vec<P>),
    /// The result (`None` if the worker stopped without one).
    Done(Option<T>),
}

impl<P, T> ProgressReceiver<P, T> {
    /// Waits for the next batch of progress events or the result.
    pub fn next(&mut self) -> impl Future<Output = ProgressEvent<P, T>> + '_ {
        std::future::poll_fn(move |cx| {
            let mut s = self.shared.lock().unwrap();
            if !s.events.is_empty() {
                return Poll::Ready(ProgressEvent::Progress(std::mem::take(&mut s.events)));
            }
            if s.closed {
                return Poll::Ready(ProgressEvent::Done(s.result.take()));
            }
            s.waker = Some(cx.waker().clone());
            Poll::Pending
        })
    }
}

/// Runs `work` on a background thread and completes with its result, like
/// Flutter's `compute`. Use it for anything that would block the UI.
///
/// A browser page has one thread, so there the work runs on it: it still
/// completes, but it holds the frame up while it does.
pub fn compute<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = T> {
    let (tx, rx) = oneshot();
    #[cfg(target_family = "wasm")]
    tx.send(work());
    #[cfg(not(target_family = "wasm"))]
    std::thread::Builder::new()
        .name("crust-compute".into())
        .spawn(move || tx.send(work()))
        .expect("crust: failed to start a background thread");
    async move { rx.await.expect("crust: background work panicked") }
}

/// Completes after `duration`, like Dart's `Future.delayed`.
pub fn delayed(duration: Duration) -> impl Future<Output = ()> {
    let (tx, rx) = oneshot::<()>();
    timer_thread().lock().unwrap().push((Instant::now() + duration, tx));
    timer_signal().notify_all();
    async move {
        rx.await;
    }
}

type Timers = Mutex<Vec<(Instant, Sender<()>)>>;

fn timer_signal() -> &'static Condvar {
    static SIGNAL: OnceLock<Condvar> = OnceLock::new();
    SIGNAL.get_or_init(Condvar::new)
}

/// One thread serves every [`delayed`] future. In a browser there is no thread
/// to serve them with, so timers are checked as frames are drawn instead.
fn timer_thread() -> &'static Timers {
    static TIMERS: OnceLock<&'static Timers> = OnceLock::new();
    TIMERS.get_or_init(|| {
        let timers: &'static Timers = Box::leak(Box::new(Mutex::new(Vec::new())));
        #[cfg(target_family = "wasm")]
        return timers;
        #[cfg(not(target_family = "wasm"))]
        std::thread::Builder::new()
            .name("crust-timers".into())
            .spawn(move || {
                let mut guard = timers.lock().unwrap();
                loop {
                    let now = Instant::now();
                    let (due, waiting): (Vec<_>, Vec<_>) = guard.drain(..).partition(|(at, _)| *at <= now);
                    *guard = waiting;
                    for (_, tx) in due {
                        tx.send(());
                    }
                    let next = guard.iter().map(|(at, _)| *at).min();
                    guard = match next {
                        Some(at) => timer_signal().wait_timeout(guard, at.saturating_duration_since(Instant::now())).unwrap().0,
                        None => timer_signal().wait(guard).unwrap(),
                    };
                }
            })
            .expect("crust: failed to start the timer thread");
        timers
    })
}

// ---------------------------------------------------------------------------
// Task: a shared handle to a future's result
// ---------------------------------------------------------------------------

/// The state of an asynchronous computation, like Flutter's `ConnectionState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    /// No future was provided.
    None,
    /// The future is running.
    Waiting,
    /// The future completed (with data or an error).
    Done,
}

/// An error produced by a failed future, shown by `FutureBuilder`.
#[derive(Clone, Debug, PartialEq)]
pub struct AsyncError(pub String);

impl fmt::Display for AsyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AsyncError {}

enum TaskState<T> {
    Running,
    Done(Result<T, AsyncError>),
}

/// A running future whose result can be observed by many readers, like a Dart
/// `Future` stored in a field. Clone it freely; every clone sees the same result.
///
/// Create it once (in `init_state` or an event handler), keep it in your state and
/// hand it to a [`FutureBuilder`](crate::widgets::FutureBuilder) in `build`.
pub struct Task<T> {
    state: Rc<RefCell<TaskState<T>>>,
}

impl<T> Clone for Task<T> {
    fn clone(&self) -> Self {
        Task { state: self.state.clone() }
    }
}

impl<T> fmt::Debug for Task<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match &*self.state.borrow() {
            TaskState::Running => "running",
            TaskState::Done(Ok(_)) => "done",
            TaskState::Done(Err(_)) => "failed",
        };
        write!(f, "Task({state})")
    }
}

impl<T: 'static> Task<T> {
    /// Starts `future`; a rebuild is scheduled when it completes.
    pub fn new(future: impl Future<Output = T> + 'static) -> Task<T> {
        Self::try_new(async move { Ok::<T, AsyncError>(future.await) })
    }

    /// Starts a fallible future. `Err` values show up as `snapshot.error`.
    pub fn try_new<E: fmt::Display>(future: impl Future<Output = Result<T, E>> + 'static) -> Task<T> {
        let state = Rc::new(RefCell::new(TaskState::Running));
        let slot = state.clone();
        spawn(async move {
            let result = future.await.map_err(|e| AsyncError(e.to_string()));
            *slot.borrow_mut() = TaskState::Done(result);
            mark_needs_build();
        });
        Task { state }
    }

    /// An already-completed task (Dart's `Future.value`).
    pub fn value(value: T) -> Task<T> {
        Task { state: Rc::new(RefCell::new(TaskState::Done(Ok(value)))) }
    }

    /// An already-failed task (Dart's `Future.error`).
    pub fn error(message: impl Into<String>) -> Task<T> {
        Task { state: Rc::new(RefCell::new(TaskState::Done(Err(AsyncError(message.into()))))) }
    }

    pub fn is_done(&self) -> bool {
        matches!(&*self.state.borrow(), TaskState::Done(_))
    }

    /// The current snapshot of this task.
    pub fn snapshot(&self) -> AsyncSnapshot<T>
    where
        T: Clone,
    {
        match &*self.state.borrow() {
            TaskState::Running => AsyncSnapshot::waiting(),
            TaskState::Done(Ok(v)) => AsyncSnapshot::with_data(ConnectionState::Done, v.clone()),
            TaskState::Done(Err(e)) => AsyncSnapshot::with_error(ConnectionState::Done, e.clone()),
        }
    }
}

/// An immutable view of the latest state of an asynchronous computation, like
/// Flutter's `AsyncSnapshot`: `snapshot.has_data`, `snapshot.data`, `snapshot.error`.
#[derive(Clone, Debug, PartialEq)]
pub struct AsyncSnapshot<T> {
    pub connection_state: ConnectionState,
    pub data: Option<T>,
    pub error: Option<AsyncError>,
    pub has_data: bool,
    pub has_error: bool,
}

impl<T> AsyncSnapshot<T> {
    pub fn nothing() -> Self {
        AsyncSnapshot { connection_state: ConnectionState::None, data: None, error: None, has_data: false, has_error: false }
    }

    pub fn waiting() -> Self {
        AsyncSnapshot { connection_state: ConnectionState::Waiting, ..Self::nothing() }
    }

    pub fn with_data(state: ConnectionState, data: T) -> Self {
        AsyncSnapshot { connection_state: state, data: Some(data), error: None, has_data: true, has_error: false }
    }

    pub fn with_error(state: ConnectionState, error: AsyncError) -> Self {
        AsyncSnapshot { connection_state: state, data: None, error: Some(error), has_data: false, has_error: true }
    }

    /// The data, panicking if there is none (Dart's `snapshot.requireData`).
    pub fn require_data(&self) -> &T {
        match (&self.data, &self.error) {
            (Some(d), _) => d,
            (None, Some(e)) => panic!("AsyncSnapshot has an error: {e}"),
            (None, None) => panic!("AsyncSnapshot has neither data nor error"),
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers for `await` in the flutter! syntax
// ---------------------------------------------------------------------------

/// The error type of `async` callbacks written in `flutter!` syntax: anything
/// thrown by an awaited `Result`.
pub type DynError = Box<dyn std::error::Error + 'static>;

/// Logs an error that escaped an `async` callback, like Dart's unhandled
/// exception report.
pub fn report_error(error: &dyn fmt::Display) {
    let message = format!("crust: unhandled exception in async callback: {error}");
    #[cfg(target_os = "android")]
    crate::android::log(&message);
    eprintln!("{message}");
}

#[doc(hidden)]
pub struct AwaitWrap<T>(pub RefCell<Option<T>>);

impl<T> AwaitWrap<T> {
    pub fn new(value: T) -> Self {
        AwaitWrap(RefCell::new(Some(value)))
    }
    fn take(&self) -> T {
        self.0.borrow_mut().take().expect("awaited value taken twice")
    }
}

/// `await` of a `Result`: an `Err` is "thrown" (propagated with `?`).
#[doc(hidden)]
pub trait AwaitViaResult {
    type Output;
    fn __crust_await(&self) -> Result<Self::Output, DynError>;
}

impl<T, E: Into<DynError>> AwaitViaResult for AwaitWrap<Result<T, E>> {
    type Output = T;
    fn __crust_await(&self) -> Result<T, DynError> {
        self.take().map_err(Into::into)
    }
}

/// `await` of anything else: the value itself.
#[doc(hidden)]
pub trait AwaitViaValue {
    type Output;
    fn __crust_await(&self) -> Result<Self::Output, DynError>;
}

impl<T> AwaitViaValue for &AwaitWrap<T> {
    type Output = T;
    fn __crust_await(&self) -> Result<T, DynError> {
        Ok(self.take())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_on_runs_compute_and_delayed() {
        let v = block_on(async {
            let a = compute(|| 20 + 1).await;
            delayed(Duration::from_millis(20)).await;
            a * 2
        });
        assert_eq!(v, 42);
    }

    #[test]
    fn task_snapshot_progresses() {
        let task = Task::new(async { compute(|| 7).await });
        assert_eq!(task.snapshot().connection_state, ConnectionState::Waiting);
        block_on({
            let t = task.clone();
            async move {
                while !t.is_done() {
                    delayed(Duration::from_millis(5)).await;
                }
            }
        });
        let s = task.snapshot();
        assert!(s.has_data);
        assert_eq!(s.data, Some(7));
    }

    #[test]
    fn failed_task_has_error() {
        let task: Task<i32> = Task::try_new(async { Err::<i32, _>("boom") });
        block_on(async {});
        let s = task.snapshot();
        assert!(s.has_error);
        assert_eq!(s.error.unwrap().0, "boom");
    }

    #[test]
    fn await_wrap_picks_result_or_value() {
        let r: Result<i32, std::io::Error> = Ok(3);
        assert_eq!(AwaitWrap::new(r).__crust_await().unwrap(), 3);
        let e: Result<i32, std::io::Error> = Err(std::io::Error::other("x"));
        assert!(AwaitWrap::new(e).__crust_await().is_err());
        assert_eq!((&AwaitWrap::new(5u8)).__crust_await().unwrap(), 5);
        assert_eq!((&AwaitWrap::new(Some(1))).__crust_await().unwrap(), Some(1));
    }
}
