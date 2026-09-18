// Hide the console window on Windows in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use crust::material::*;

#[crust::main]
fn main() {
    run_app(MyApp);
}

struct MyApp;

impl StatelessWidget for MyApp {
    // This widget is the root of your application.
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            MaterialApp(
                title: "Crust Demo",
                theme: ThemeData(
                    colorScheme: ColorScheme.fromSeed(seedColor: Colors.deepPurple),
                    useMaterial3: true,
                ),
                home: const MyHomePage(title: "Crust Demo Home Page"),
            )
        }
    }
}

// This widget is the home page of your application. It is stateful, meaning
// that it has a State object (defined below) that contains fields that affect
// how it looks.
struct MyHomePage {
    title: String,
}

impl StatefulWidget for MyHomePage {
    type State = MyHomePageState;

    fn create_state(&self) -> MyHomePageState {
        MyHomePageState { counter: 0 }
    }
}

struct MyHomePageState {
    counter: i32,
}

impl State for MyHomePageState {
    type Widget = MyHomePage;

    // This method is rerun every time setState is called.
    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        flutter! {
            return Scaffold(
                appBar: AppBar(
                    backgroundColor: Theme.of(context).colorScheme.inversePrimary,
                    title: Text(
                        widget.title,
                        style: TextStyle(fontFamily: "Pacifico", fontSize: 24),
                    ),
                ),
                body: Center(
                    child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: <Widget>[
                            Image.asset("assets/logo.png", width: 96, height: 96),
                            SizedBox(height: 16),
                            const Text("You have pushed the button this many times:"),
                            Text(
                                "${self.counter}",
                                style: Theme.of(context).textTheme.headlineMedium,
                            ),
                        ],
                    ),
                ),
                floatingActionButton: FloatingActionButton(
                    onPressed: () {
                        // setState tells the framework that something changed in
                        // this State, which causes build to run again.
                        setState(() {
                            self.counter++;
                        });
                    },
                    tooltip: "Increment",
                    child: const Icon(Icons.add),
                ),
            );
        }
    }
}
