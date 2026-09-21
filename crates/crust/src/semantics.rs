//! What the app looks like to someone who cannot see it.
//!
//! Every frame that is painted can also describe itself: a tree of nodes with
//! a role (button, heading, text field), a label, a value, and the actions that
//! can be taken on them. Screen readers read that tree — Narrator on Windows,
//! VoiceOver on macOS, Orca on Linux — through [AccessKit](https://accesskit.dev).
//!
//! Most of it happens by itself: text describes itself, buttons know they are
//! buttons, a checkbox reports whether it is checked. Use [`Semantics`] when a
//! widget cannot be understood from what it draws:
//!
//! ```ignore
//! Semantics::new(IconButton::new(Icon::new(Icons::DELETE)).on_pressed(delete))
//!     .label("Delete this note")
//! ```
//!
//! and [`Semantics::hidden`] for decoration that should not be read out at all.

use std::cell::RefCell;
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::framework::{BuildContext, IntoWidget, RenderObjectWidget, VoidCallback, Widget};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::render::{HitTestResult, RenderObject};

/// What kind of thing a node is. Screen readers say these out loud ("button",
/// "heading"), and they decide how a node can be reached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// Text with nothing special about it.
    #[default]
    Text,
    Button,
    Link,
    Image,
    Header,
    TextField,
    CheckBox,
    RadioButton,
    Switch,
    Slider,
    ProgressIndicator,
    List,
    ListItem,
    Tab,
    Dialog,
    /// A box that only groups other things together.
    Group,
}

/// What can be done to a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tap,
    Increase,
    Decrease,
    Focus,
}

/// Everything known about one node, apart from where it is.
#[derive(Clone, Default)]
pub struct Properties {
    pub role: Role,
    pub label: Option<String>,
    /// What the node holds now: the text in a field, "14" for a slider.
    pub value: Option<String>,
    /// What it is for, when the label does not say ("Enter your email").
    pub hint: Option<String>,
    pub checked: Option<bool>,
    pub selected: Option<bool>,
    pub enabled: bool,
    pub focused: bool,
    /// `(value, min, max)` for sliders and progress indicators.
    pub range: Option<(f64, f64, f64)>,
    pub on_tap: Option<VoidCallback>,
    pub on_increase: Option<VoidCallback>,
    pub on_decrease: Option<VoidCallback>,
    /// Nothing inside this node is described: it speaks for its children.
    pub merge_children: bool,
    /// Neither this node nor anything below it is described at all.
    pub hidden: bool,
}

impl Properties {
    pub fn new(role: Role) -> Properties {
        Properties { role, enabled: true, ..Properties::default() }
    }
}

/// Named for use outside this module, where `Role` alone would be vague.
pub use self::Role as SemanticsRole;
/// Named for use outside this module.
pub use self::Properties as SemanticsProperties;

/// A node of the semantics tree: one thing on the screen, where it is, and
/// what can be done with it.
#[derive(Clone)]
pub struct Node {
    /// Stable between frames, so a screen reader can follow a node as it moves.
    pub id: u64,
    pub rect: Rect,
    pub properties: Properties,
    pub children: Vec<Node>,
}

impl Node {
    /// The text a screen reader would say for this node: its own label, or the
    /// labels of everything inside it.
    pub fn spoken_label(&self) -> String {
        if let Some(label) = &self.properties.label {
            return label.clone();
        }
        let mut parts = Vec::new();
        self.collect_labels(&mut parts);
        parts.join(" ")
    }

    fn collect_labels(&self, out: &mut Vec<String>) {
        if let Some(label) = &self.properties.label {
            out.push(label.clone());
        }
        for child in &self.children {
            child.collect_labels(out);
        }
    }

    /// Every node in the tree, parents before children.
    pub fn flatten(&self) -> Vec<&Node> {
        let mut out = vec![self];
        for child in &self.children {
            out.extend(child.flatten());
        }
        out
    }

    /// The first node whose spoken label is `label`.
    pub fn find(&self, label: &str) -> Option<&Node> {
        self.flatten().into_iter().find(|n| n.spoken_label() == label)
    }

    /// Every node with this role.
    pub fn by_role(&self, role: Role) -> Vec<&Node> {
        self.flatten().into_iter().filter(|n| n.properties.role == role).collect()
    }
}

// ---------------------------------------------------------------------------
// Recording, done while the frame is painted
// ---------------------------------------------------------------------------

struct Recorder {
    /// Nodes still being painted, outermost first.
    stack: Vec<Node>,
    /// Finished top-level nodes.
    roots: Vec<Node>,
    /// How deep inside a hidden subtree we are.
    hidden: u32,
}

thread_local! {
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
    /// The tree from the last frame that was described.
    static TREE: RefCell<Option<Rc<Node>>> = const { RefCell::new(None) };
    /// Whether anything is listening. Nothing is recorded until something is.
    static WANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Turns the description of frames on or off. The engine only does this work
/// when a screen reader (or a test) has asked for it.
pub fn set_enabled(enabled: bool) {
    WANTED.with(|w| w.set(enabled));
    if !enabled {
        TREE.with(|t| *t.borrow_mut() = None);
    }
}

pub fn enabled() -> bool {
    WANTED.with(|w| w.get())
}

/// Starts recording a frame. Called by the engine before it paints.
pub(crate) fn begin_frame() {
    if !enabled() {
        return;
    }
    RECORDER.with(|r| *r.borrow_mut() = Some(Recorder { stack: Vec::new(), roots: Vec::new(), hidden: 0 }));
}

/// Ends recording and keeps the tree. Called after the frame is painted.
pub(crate) fn end_frame(size: Size) {
    let Some(recorder) = RECORDER.with(|r| r.borrow_mut().take()) else { return };
    let mut roots = recorder.roots;
    // Anything left open (a node whose paint did not finish) still counts.
    for node in recorder.stack.into_iter().rev() {
        roots.push(node);
    }
    let root = Node {
        id: 1,
        rect: Rect::from_ltwh(0.0, 0.0, size.width, size.height),
        properties: Properties { role: Role::Group, enabled: true, ..Properties::default() },
        children: roots,
    };
    TREE.with(|t| *t.borrow_mut() = Some(Rc::new(root)));
}

/// The description of the last frame.
pub fn tree() -> Option<Rc<Node>> {
    TREE.with(|t| t.borrow().clone())
}

/// Whether a frame is being described right now.
pub(crate) fn recording() -> bool {
    RECORDER.with(|r| r.borrow().is_some())
}

/// Opens a node. Everything described until [`exit`] belongs to it.
pub(crate) fn enter(id: u64, rect: Rect, properties: Properties) {
    RECORDER.with(|r| {
        let mut recorder = r.borrow_mut();
        let Some(recorder) = recorder.as_mut() else { return };
        if recorder.hidden > 0 || properties.hidden {
            recorder.hidden += 1;
            return;
        }
        recorder.stack.push(Node { id, rect, properties, children: Vec::new() });
    });
}

/// Closes the node opened by [`enter`].
pub(crate) fn exit() {
    RECORDER.with(|r| {
        let mut recorder = r.borrow_mut();
        let Some(recorder) = recorder.as_mut() else { return };
        if recorder.hidden > 0 {
            recorder.hidden -= 1;
            return;
        }
        let Some(node) = recorder.stack.pop() else { return };
        match recorder.stack.last_mut() {
            Some(parent) => parent.children.push(node),
            None => recorder.roots.push(node),
        }
    });
}

/// Describes a leaf: text, an icon, a picture.
pub(crate) fn leaf(id: u64, rect: Rect, properties: Properties) {
    enter(id, rect, properties);
    exit();
}

// ---------------------------------------------------------------------------
// The Semantics widget
// ---------------------------------------------------------------------------

/// Describes its child for assistive technology — Flutter's `Semantics`.
pub struct Semantics {
    child: Widget,
    properties: Properties,
}

impl Semantics {
    pub fn new<M>(child: impl IntoWidget<M>) -> Semantics {
        Semantics { child: child.into_widget(), properties: Properties::new(Role::Group) }
    }

    /// A subtree nothing should read: a decorative picture, a spacer.
    pub fn hidden<M>(child: impl IntoWidget<M>) -> Semantics {
        let mut s = Semantics::new(child);
        s.properties.hidden = true;
        s
    }

    pub fn label(mut self, label: impl Into<String>) -> Semantics {
        self.properties.label = Some(label.into());
        self
    }

    pub fn value(mut self, value: impl Into<String>) -> Semantics {
        self.properties.value = Some(value.into());
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Semantics {
        self.properties.hint = Some(hint.into());
        self
    }

    pub fn role(mut self, role: Role) -> Semantics {
        self.properties.role = role;
        self
    }

    /// Marks this as a button, and what pressing it does.
    pub fn button(mut self, on_tap: Option<VoidCallback>) -> Semantics {
        self.properties.role = Role::Button;
        self.properties.enabled = on_tap.is_some();
        self.properties.on_tap = on_tap;
        self
    }

    pub fn checked(mut self, checked: bool) -> Semantics {
        self.properties.checked = Some(checked);
        self
    }

    pub fn selected(mut self, selected: bool) -> Semantics {
        self.properties.selected = Some(selected);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Semantics {
        self.properties.enabled = enabled;
        self
    }

    pub fn focused(mut self, focused: bool) -> Semantics {
        self.properties.focused = focused;
        self
    }

    /// A value with a range, for sliders and progress.
    pub fn range(mut self, value: f64, min: f64, max: f64) -> Semantics {
        self.properties.range = Some((value, min, max));
        self
    }

    pub fn on_tap(mut self, f: impl Fn() + 'static) -> Semantics {
        self.properties.on_tap = Some(Rc::new(f));
        self
    }

    pub fn on_increase(mut self, f: impl Fn() + 'static) -> Semantics {
        self.properties.on_increase = Some(Rc::new(f));
        self
    }

    pub fn on_decrease(mut self, f: impl Fn() + 'static) -> Semantics {
        self.properties.on_decrease = Some(Rc::new(f));
        self
    }

    /// Reads the whole subtree as one thing, the way a list row is read as one
    /// sentence rather than as five separate pieces.
    pub fn merge(mut self) -> Semantics {
        self.properties.merge_children = true;
        self
    }

    pub fn properties(mut self, properties: Properties) -> Semantics {
        self.properties = properties;
        self
    }
}

impl RenderObjectWidget for Semantics {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderSemantics {
            id: cx.element_id().value(),
            properties: self.properties.clone(),
            child: cx.build_child(0, &self.child),
            size: Size::ZERO,
        })
    }
}

struct RenderSemantics {
    id: u64,
    properties: Properties,
    child: Box<dyn RenderObject>,
    size: Size,
}

impl RenderObject for RenderSemantics {
    fn layout(&mut self, constraints: BoxConstraints) -> Size {
        self.size = self.child.layout(constraints);
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        if !recording() {
            self.child.paint(canvas, offset);
            return;
        }
        enter(self.id, Rect::from_offset_size(offset, self.size), self.properties.clone());
        self.child.paint(canvas, offset);
        exit();
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        self.child.hit_test(position, result)
    }

    fn parent_data(&self) -> crate::render::ParentData {
        self.child.parent_data()
    }
}
