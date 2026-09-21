//! What the app tells assistive technology: the labels, roles, values and
//! actions a screen reader reads out and can act on.

use crust::material::*;
use crust::semantics::{Role, Semantics};
use crust::testing::WidgetTester;

struct Form;

struct FormState {
    agreed: bool,
    notify: bool,
    count: i32,
    controller: TextEditingController,
}

impl StatefulWidget for Form {
    type State = FormState;
    fn create_state(&self) -> FormState {
        FormState { agreed: false, notify: true, count: 0, controller: TextEditingController::new() }
    }
}

impl State for FormState {
    type Widget = Form;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Sign up")))
            .body(Column::new(children![
                TextField::new()
                    .controller(self.controller.clone())
                    .decoration(InputDecoration::new().label_text("Email").hint_text("you@example.com")),
                Checkbox::new(self.agreed).on_changed(context.set_state_with(|s, v| s.agreed = v)),
                Switch::new(self.notify).on_changed(context.set_state_with(|s, v| s.notify = v)),
                ElevatedButton::new(Text::new("Continue")).on_pressed(context.set_state(|s| s.count += 1)),
                ElevatedButton::new(Text::new("Disabled")),
                Semantics::new(Container::new().width(40.0).height(40.0).color(Colors::BLUE))
                    .label("Colour swatch")
                    .role(Role::Image),
                Semantics::hidden(Container::new().width(10.0).height(10.0).color(Colors::GREY)),
                Text::new(format!("Pressed {} times", self.count)),
            ]))
            .into_widget()
    }
}

#[test]
fn the_screen_describes_itself() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(Form));
    let tree = tester.semantics();

    // Text is read out as it is written.
    assert!(tree.find("Sign up").is_some(), "the title should be described");
    assert!(tree.find("Pressed 0 times").is_some());

    // A button knows it is a button, and takes its name from its label.
    let buttons = tree.by_role(Role::Button);
    let names: Vec<String> = buttons.iter().map(|b| b.spoken_label()).collect();
    assert!(names.contains(&"Continue".to_string()), "{names:?}");
    assert!(names.contains(&"Disabled".to_string()), "{names:?}");

    // A button with nothing to do is described as disabled.
    let continue_button = buttons.iter().find(|b| b.spoken_label() == "Continue").unwrap();
    let disabled = buttons.iter().find(|b| b.spoken_label() == "Disabled").unwrap();
    assert!(continue_button.properties.enabled);
    assert!(!disabled.properties.enabled);
    assert!(continue_button.properties.on_tap.is_some());
    assert!(disabled.properties.on_tap.is_none());

    // Every node says where it is, so a screen reader can point at it.
    assert!(continue_button.rect.width > 0.0 && continue_button.rect.height > 0.0);

    // Controls report their state.
    let checkbox = tree.by_role(Role::CheckBox).first().copied().expect("a checkbox");
    assert_eq!(checkbox.properties.checked, Some(false));
    let switch = tree.by_role(Role::Switch).first().copied().expect("a switch");
    assert_eq!(switch.properties.checked, Some(true));

    // A text field reports its label, what is in it, and its hint.
    let field = tree.by_role(Role::TextField).first().copied().expect("a text field");
    assert_eq!(field.properties.label.as_deref(), Some("Email"));
    assert_eq!(field.properties.value.as_deref(), Some(""));
    assert_eq!(field.properties.hint.as_deref(), Some("you@example.com"));

    // Something described by hand.
    let swatch = tree.find("Colour swatch").expect("the swatch");
    assert_eq!(swatch.properties.role, Role::Image);

    // And something hidden on purpose is not in the tree at all.
    assert_eq!(tree.flatten().iter().filter(|n| n.rect.width == 10.0).count(), 0);
}

#[test]
fn the_description_follows_what_changes() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(Form));
    let tree = tester.semantics();
    let button = tree.find("Continue").expect("the button").clone();
    assert_eq!(tree.by_role(Role::CheckBox)[0].properties.checked, Some(false));

    // Acting on a node does what tapping it would.
    (button.properties.on_tap.clone().expect("the button can be pressed"))();
    tester.pump();
    assert!(tester.semantics().find("Pressed 1 times").is_some());

    // Tapping the checkbox is reported the next time the screen is described.
    let checkbox = tester.semantics().by_role(Role::CheckBox)[0].clone();
    (checkbox.properties.on_tap.clone().expect("the checkbox can be tapped"))();
    tester.pump();
    assert_eq!(tester.semantics().by_role(Role::CheckBox)[0].properties.checked, Some(true));
}

#[test]
fn typing_is_reported_and_passwords_are_not() {
    let controller = TextEditingController::new();
    let mut tester = WidgetTester::new(
        MaterialApp::new().home(
            Column::new(children![
                TextField::new().controller(controller.clone()).decoration(InputDecoration::new().label_text("Email")),
                TextField::new().obscure_text(true).decoration(InputDecoration::new().label_text("Password")),
            ]),
        ),
    );
    controller.set_text("someone@example.com");
    tester.pump();
    let tree = tester.semantics();
    let fields = tree.by_role(Role::TextField);
    let email = fields.iter().find(|f| f.properties.label.as_deref() == Some("Email")).expect("email");
    assert_eq!(email.properties.value.as_deref(), Some("someone@example.com"));

    tester.tap_text("Password");
    tester.enter_text("hunter2");
    let tree = tester.semantics();
    let fields = tree.by_role(Role::TextField);
    let password = fields.iter().find(|f| f.properties.label.as_deref() == Some("Password")).expect("password");
    let value = password.properties.value.clone().unwrap_or_default();
    assert!(!value.contains("hunter2"), "a password must not be read out: {value}");
    assert!(value.chars().all(|c| c == '\u{2022}'), "it is read as bullets: {value}");
}

#[test]
fn nothing_is_described_until_something_asks() {
    crust::semantics::set_enabled(false);
    let mut tester = WidgetTester::new(MaterialApp::new().home(Text::new("Quiet")));
    tester.pump();
    assert!(crust::semantics::tree().is_none(), "no description without a listener");

    // And it comes back the moment one does.
    assert!(tester.semantics().find("Quiet").is_some());
}

/// A list row is one thing to a screen reader, not five.
#[test]
fn a_list_row_is_read_as_one_sentence() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(ListView::new(children![
        ListTile::new()
            .leading(Icon::new(Icons::HOME))
            .title(Text::new("Inbox"))
            .subtitle(Text::new("3 new messages"))
            .on_tap(|| {}),
        ListTile::new().title(Text::new("Archive")),
    ])));
    let tree = tester.semantics();
    let rows = tree.by_role(Role::ListItem);
    assert_eq!(rows.len(), 2, "one node per row");
    assert_eq!(rows[0].spoken_label(), "Inbox 3 new messages");
    assert!(rows[0].properties.on_tap.is_some(), "the row can be opened");
    assert!(rows[1].properties.on_tap.is_none(), "and this one cannot");
}
