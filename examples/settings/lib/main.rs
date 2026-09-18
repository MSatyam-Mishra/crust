// Hide the console window on Windows in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use crust::swiftui::*;

#[crust::main]
fn main() {
    run_app(WindowGroup::new(SettingsView).title("Settings"));
}

struct SettingsView;

impl StatefulWidget for SettingsView {
    type State = SettingsState;

    fn create_state(&self) -> SettingsState {
        SettingsState {
            name: String::new(),
            wifi: true,
            bluetooth: false,
            favorites: vec!["Crust".into(), "Rust".into(), "SwiftUI".into()],
        }
    }
}

struct SettingsState {
    name: String,
    wifi: bool,
    bluetooth: bool,
    favorites: Vec<String>,
}

impl State for SettingsState {
    type Widget = SettingsView;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        swift! {
            NavigationStack {
                List {
                    Section("Profile") {
                        TextField("Your name", text: $self.name)
                        Label(self.name.isEmpty ? "Hello, stranger" : "Hello, {self.name}!", systemImage: "person")
                    }
                    Section(header: "Connectivity", footer: "Turning off Wi-Fi saves power.") {
                        Toggle("Wi-Fi", isOn: $self.wifi)
                        Toggle("Bluetooth", isOn: $self.bluetooth)
                    }
                    Section(header: "Favorites", footer: "{self.favorites.count} items") {
                        ForEach(self.favorites) { item in
                            NavigationLink(item) {
                                VStack(spacing: 12) {
                                    Image(systemName: "star.fill")
                                        .font(.largeTitle)
                                        .foregroundColor(.orange)
                                    Text("{item} is a favorite").font(.title2)
                                }
                                .navigationTitle(item)
                            }
                        }
                        Button("Add another") {
                            self.favorites.append(format!("Item {}", self.favorites.len() + 1))
                        }
                    }
                }
                .navigationTitle("Settings")
            }
        }
    }
}
