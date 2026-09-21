//! The bridge between Crust's [semantics](crate::semantics) and the assistive
//! technology each platform provides, through
//! [AccessKit](https://accesskit.dev): Narrator and other screen readers on
//! Windows, VoiceOver on macOS, Orca and anything else on AT-SPI on Linux.
//!
//! Nothing here runs until a screen reader asks: the platform tells us it wants
//! a tree, the engine starts describing the frames it paints, and this turns
//! those descriptions into the form AccessKit wants.

use accesskit::{Action, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};

use crate::semantics;

/// The root of the tree AccessKit sees. Crust's own node ids come from element
/// identities, which are hashes, so the root is given an id of its own.
const ROOT: NodeId = NodeId(1);

/// Turns the description of the last painted frame into an AccessKit update.
pub(crate) fn tree_update(title: &str) -> Option<TreeUpdate> {
    let described = semantics::tree()?;
    let mut nodes = Vec::new();
    let mut root = Node::new(Role::Window);
    root.set_label(title.to_string());
    let children: Vec<NodeId> = described.children.iter().map(|child| convert(child, &mut nodes)).collect();
    root.set_children(children);
    nodes.push((ROOT, root));

    // Whatever the app says has keyboard focus, so a screen reader follows the
    // caret; the window itself when nothing does.
    let focus = focused_node(&described).unwrap_or(ROOT);
    let mut tree = TreeInfo::new(ROOT);
    tree.toolkit_name = Some("Crust".to_string());
    tree.toolkit_version = Some(env!("CARGO_PKG_VERSION").to_string());
    Some(TreeUpdate { nodes, tree: Some(tree), tree_id: TreeId::ROOT, focus })
}

/// A tree with nothing in it but the window, for the moment before the first
/// frame has been described.
pub(crate) fn empty_update(title: &str) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label(title.to_string());
    TreeUpdate {
        nodes: vec![(ROOT, root)],
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus: ROOT,
    }
}

/// The node the app says has keyboard focus, if any.
fn focused_node(node: &semantics::Node) -> Option<NodeId> {
    node.flatten().into_iter().find(|n| n.properties.focused).map(|n| NodeId(n.id))
}

/// Converts one node and everything below it, appending to `out`, and returns
/// its id.
fn convert(node: &semantics::Node, out: &mut Vec<(NodeId, Node)>) -> NodeId {
    let id = NodeId(node.id);
    let properties = &node.properties;
    let mut converted = Node::new(role_of(properties.role));
    converted.set_bounds(Rect {
        x0: node.rect.left as f64,
        y0: node.rect.top as f64,
        x1: node.rect.right() as f64,
        y1: node.rect.bottom() as f64,
    });
    // A button is read by its own name, which is usually the text inside it.
    let label = node.spoken_label();
    if !label.is_empty() {
        // AccessKit reads plain text out of its value and everything else out
        // of its label; putting a label on text would leave it nameless.
        if role_of(properties.role) == Role::Label {
            converted.set_value(label);
        } else {
            converted.set_label(label);
        }
    }
    if let Some(value) = &properties.value {
        converted.set_value(value.clone());
    }
    if let Some(hint) = &properties.hint {
        converted.set_description(hint.clone());
    }
    if let Some(checked) = properties.checked {
        converted.set_toggled(if checked { Toggled::True } else { Toggled::False });
    }
    if let Some(selected) = properties.selected {
        converted.set_selected(selected);
    }
    if let Some((value, min, max)) = properties.range {
        converted.set_numeric_value(value);
        converted.set_min_numeric_value(min);
        converted.set_max_numeric_value(max);
    }
    if !properties.enabled {
        converted.set_disabled();
    }
    if properties.on_tap.is_some() {
        converted.add_action(Action::Click);
    }
    if properties.on_increase.is_some() {
        converted.add_action(Action::Increment);
    }
    if properties.on_decrease.is_some() {
        converted.add_action(Action::Decrement);
    }
    if properties.focused {
        converted.add_action(Action::Focus);
    }

    // A node that speaks for everything inside it hides them: a screen reader
    // should read "Continue, button", not "Continue" and then "button".
    let children: Vec<NodeId> = if properties.merge_children {
        Vec::new()
    } else {
        node.children.iter().map(|child| convert(child, out)).collect()
    };
    converted.set_children(children);
    out.push((id, converted));
    id
}

fn role_of(role: semantics::Role) -> Role {
    match role {
        semantics::Role::Text => Role::Label,
        semantics::Role::Button => Role::Button,
        semantics::Role::Link => Role::Link,
        semantics::Role::Image => Role::Image,
        semantics::Role::Header => Role::Heading,
        semantics::Role::TextField => Role::TextInput,
        semantics::Role::CheckBox => Role::CheckBox,
        semantics::Role::RadioButton => Role::RadioButton,
        semantics::Role::Switch => Role::Switch,
        semantics::Role::Slider => Role::Slider,
        semantics::Role::ProgressIndicator => Role::ProgressIndicator,
        semantics::Role::List => Role::List,
        semantics::Role::ListItem => Role::ListItem,
        semantics::Role::Tab => Role::Tab,
        semantics::Role::Dialog => Role::Dialog,
        semantics::Role::Group => Role::GenericContainer,
    }
}

/// Carries out what an assistive technology asked for: pressing a button,
/// moving a slider, focusing a field.
pub(crate) fn perform(request: &accesskit::ActionRequest) -> bool {
    let Some(tree) = semantics::tree() else { return false };
    let Some(node) = tree.flatten().into_iter().find(|n| n.id == request.target_node.0) else { return false };
    let properties = &node.properties;
    let action = match request.action {
        Action::Click => properties.on_tap.clone(),
        Action::Increment => properties.on_increase.clone(),
        Action::Decrement => properties.on_decrease.clone(),
        _ => None,
    };
    match action {
        Some(run) => {
            run();
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::*;
    use crate::testing::WidgetTester;

    /// What a screen reader is handed for a small screen.
    #[test]
    fn the_tree_that_reaches_the_platform_has_names_and_actions() {
        let mut tester = WidgetTester::new(
            MaterialApp::new().home(
                Column::new(crate::children![
                    Text::new("Counter"),
                    ElevatedButton::new(Text::new("Add one")).on_pressed(|| {}),
                ]),
            ),
        );
        let _ = tester.semantics();
        let update = tree_update("Demo").expect("a described frame");
        // What a screen reader would say for each node: text speaks with its
        // value, everything else with its label.
        let names: Vec<String> = update
            .nodes
            .iter()
            .filter_map(|(_, node)| {
                if node.role() == Role::Label {
                    node.value().map(|v| v.to_string())
                } else {
                    node.label().map(|l| l.to_string())
                }
            })
            .collect();
        println!("names: {names:?}");
        assert!(names.iter().any(|n| n == "Counter"), "{names:?}");
        assert!(names.iter().any(|n| n == "Add one"), "{names:?}");
        let buttons: Vec<_> = update.nodes.iter().filter(|(_, n)| n.role() == Role::Button).collect();
        assert_eq!(buttons.len(), 1, "one button");
        assert!(buttons[0].1.supports_action(Action::Click), "and it can be pressed");
    }
}
