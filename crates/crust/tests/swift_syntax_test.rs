//! The `swift!` syntax, driven end-to-end through the widget tester.

use crust::swiftui::*;
use crust::testing::WidgetTester;

fn snapshot(tester: &WidgetTester, name: &str) {
    if let Ok(dir) = std::env::var("CRUST_SCREENSHOTS") {
        tester.screenshot(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}

// --- A counter ---------------------------------------------------------------

struct CounterView;

impl StatefulWidget for CounterView {
    type State = CounterState;
    fn create_state(&self) -> CounterState {
        CounterState { count: 0 }
    }
}

struct CounterState {
    count: i32,
}

impl State for CounterState {
    type Widget = CounterView;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        swift! {
            VStack(spacing: 16) {
                Image(systemName: "star.fill")
                    .font(.largeTitle)
                    .foregroundColor(.yellow)
                Text("Count: {self.count}")
                    .font(.title)
                    .bold()
                HStack(spacing: 12) {
                    Button("Decrement") { self.count -= 1 }
                        .buttonStyle(.bordered)
                    Button("Increment") {
                        self.count += 1
                    }
                    .buttonStyle(.borderedProminent)
                }
                if self.count >= 3 {
                    Text("That's a lot!").foregroundColor(.red)
                }
            }
            .padding()
        }
    }
}

#[test]
fn swift_counter() {
    let mut tester = WidgetTester::new(WindowGroup::new(CounterView));
    assert!(tester.has_text("Count: 0"), "texts: {:?}", tester.texts());
    for _ in 0..3 {
        tester.tap_text("Increment");
    }
    assert!(tester.has_text("Count: 3"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("That's a lot!"));
    tester.tap_text("Decrement");
    assert!(tester.has_text("Count: 2"));
    assert!(!tester.has_text("That's a lot!"));
    snapshot(&tester, "swift_counter");
}

// --- Navigation, List, Toggle, TextField bindings, ForEach -------------------

struct SettingsView;

impl StatefulWidget for SettingsView {
    type State = SettingsState;
    fn create_state(&self) -> SettingsState {
        SettingsState {
            name: String::new(),
            wifi: true,
            fruits: vec!["Apple".into(), "Banana".into(), "Cherry".into()],
        }
    }
}

struct SettingsState {
    name: String,
    wifi: bool,
    fruits: Vec<String>,
}

impl State for SettingsState {
    type Widget = SettingsView;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        swift! {
            NavigationStack {
                List {
                    Section("Profile") {
                        TextField("Your name", text: $self.name)
                        Text(self.name.isEmpty ? "Hello, stranger" : "Hello, {self.name}!")
                    }
                    Section("Network") {
                        Toggle("Wi-Fi", isOn: $self.wifi)
                        Label("Status: {if self.wifi { \"on\" } else { \"off\" }}", systemImage: "info.circle")
                    }
                    Section(header: "Fruits", footer: "{self.fruits.count} fruits") {
                        ForEach(self.fruits) { fruit in
                            NavigationLink(fruit) {
                                Text("You picked {fruit}").font(.title2)
                                    .navigationTitle(fruit)
                            }
                        }
                        Button("Add Durian") { self.fruits.append("Durian".to_string()) }
                    }
                }
                .navigationTitle("Settings")
            }
        }
    }
}

#[test]
fn swift_settings() {
    let mut tester = WidgetTester::new(WindowGroup::new(SettingsView));
    assert!(tester.has_text("Settings"), "large title; texts: {:?}", tester.texts());
    assert!(tester.has_text("PROFILE"), "section header; texts: {:?}", tester.texts());
    assert!(tester.has_text("Hello, stranger"));
    assert!(tester.has_text("Status: on"));
    assert!(tester.has_text("3 fruits"));
    snapshot(&tester, "swift_settings");

    // TextField binding writes back into state.
    tester.tap_text("Your name");
    tester.enter_text("Ada");
    assert!(tester.has_text("Hello, Ada!"), "texts: {:?}", tester.texts());

    // Toggle binding.
    let wifi = tester.find_text("Wi-Fi").unwrap();
    tester.tap_at(Offset::new(420.0 - 32.0 - 25.0, wifi.center().dy));
    assert!(tester.has_text("Status: off"), "texts: {:?}", tester.texts());

    // Button mutating a Vec via `append`.
    tester.tap_text("Add Durian");
    assert!(tester.has_text("Durian"));
    assert!(tester.has_text("4 fruits"));

    // NavigationLink pushes a page with its own title and a Back button.
    tester.tap_text("Banana");
    assert!(tester.has_text("You picked Banana"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("Back"));
    snapshot(&tester, "swift_detail");
    tester.tap_text("Back");
    assert!(tester.has_text("Settings"));
}

// --- Shapes, frames, ZStack, plain-Rust Swift-style API ------------------------

struct ShapesView;

impl StatelessWidget for ShapesView {
    fn build(&self, context: &mut BuildContext) -> Widget {
        swift! {
            ZStack {
                Color.blue.opacity(0.1)
                VStack(alignment: .leading, spacing: 12) {
                    Circle().fill(.orange).frame(width: 60, height: 60)
                    RoundedRectangle(cornerRadius: 12)
                        .fill(.green)
                        .frame(maxWidth: .infinity, maxHeight: 40)
                    Text("Shapes")
                        .font(.system(size: 24, weight: .semibold))
                        .padding(.horizontal, 8)
                        .background(.yellow)
                        .cornerRadius(6)
                }
                .padding()
            }
        }
    }
}

#[test]
fn swift_shapes() {
    let tester = WidgetTester::new(WindowGroup::new(ShapesView));
    assert!(tester.has_text("Shapes"), "texts: {:?}", tester.texts());
    snapshot(&tester, "swift_shapes");
}

#[test]
fn swift_style_in_plain_rust() {
    struct Plain;
    impl StatelessWidget for Plain {
        fn build(&self, _context: &mut BuildContext) -> Widget {
            VStack::new(children![
                Text::new("Plain Rust").font(Font::HEADLINE).foreground_color(SwiftColors::PURPLE),
                Text::new("with SwiftUI modifiers").padding(8.0).background(SwiftColors::YELLOW),
            ])
            .spacing(4.0)
            .into_widget()
        }
    }
    let tester = WidgetTester::new(WindowGroup::new(Plain));
    assert!(tester.has_text("Plain Rust"));
    assert!(tester.has_text("with SwiftUI modifiers"));
}

#[test]
fn navigation_stack_respects_safe_area() {
    let mut tester = WidgetTester::new(WindowGroup::new(SettingsView));
    let before = tester.find_text("Settings").unwrap();
    tester.set_safe_area(EdgeInsets::from_ltrb(0.0, 30.0, 0.0, 20.0));
    let after = tester.find_text("Settings").unwrap();
    assert!((after.top - before.top - 30.0).abs() < 1.0, "title moved {} px", after.top - before.top);
}
