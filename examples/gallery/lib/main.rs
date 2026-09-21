// Hide the console window on Windows in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Networking, images, pickers and data tables, written in the Flutter syntax.

use crust::material::*;

#[crust::main]
fn main() {
    run_app(GalleryApp);
}

pub struct GalleryApp;

impl StatelessWidget for GalleryApp {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            MaterialApp(
                title: "Crust Gallery",
                theme: ThemeData(
                    colorScheme: ColorScheme.fromSeed(seedColor: Colors.indigo),
                    useMaterial3: true,
                ),
                home: const GalleryPage(),
            )
        }
    }
}

pub struct GalleryPage;

pub struct GalleryPageState {
    /// Users fetched with Dio.
    users: Vec<Json>,
    loading: bool,
    error: String,
    /// The image the user picked, and the file they chose.
    photo: Option<String>,
    file: String,
    /// Progress of the download below, 0.0..=1.0.
    download: Option<f32>,
    saved_to: String,
}

impl StatefulWidget for GalleryPage {
    type State = GalleryPageState;

    fn create_state(&self) -> GalleryPageState {
        GalleryPageState {
            users: Vec::new(),
            loading: false,
            error: String::new(),
            photo: None,
            file: String::new(),
            download: None,
            saved_to: String::new(),
        }
    }
}

impl State for GalleryPageState {
    type Widget = GalleryPage;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        flutter! {
            return Scaffold(
                appBar: AppBar(
                    title: const Text("Crust Gallery"),
                    backgroundColor: Theme.of(context).colorScheme.inversePrimary,
                ),
                body: ListView(
                    padding: EdgeInsets.all(16),
                    children: <Widget>[
                        // ---------------------------------------------------------
                        // An image downloaded from the network, with a progress bar.
                        // ---------------------------------------------------------
                        const Text("Image.network", style: TextStyle(fontSize: 20)),
                        const SizedBox(height: 8),
                        ClipRRect(
                            borderRadius: BorderRadius.circular(12),
                            child: Image.network(
                                "https://picsum.photos/seed/crust/600/300",
                                height: 160,
                                fit: BoxFit.cover,
                                loadingBuilder: (context, child, progress) {
                                    if (progress == null) {
                                        return child;
                                    }
                                    return SizedBox(
                                        height: 160,
                                        child: Center(child: const CircularProgressIndicator()),
                                    );
                                },
                                errorBuilder: (context, error, stackTrace) => SizedBox(
                                    height: 160,
                                    child: Center(child: Text("Offline: ${error}")),
                                ),
                            ),
                        ),

                        // ---------------------------------------------------------
                        // An HTTP request with Dio, shown in a DataTable.
                        // ---------------------------------------------------------
                        const SizedBox(height: 24),
                        const Text("Dio + DataTable", style: TextStyle(fontSize: 20)),
                        const SizedBox(height: 8),
                        Row(
                            children: <Widget>[
                                FilledButton(
                                    onPressed: () async {
                                        setState(() {
                                            self.loading = true;
                                            self.error = String::new();
                                        });
                                        final dio = Dio(BaseOptions(
                                            baseUrl: "https://jsonplaceholder.typicode.com",
                                            connectTimeout: Duration(seconds: 10),
                                        ));
                                        try {
                                            final response = await dio.get("/users", queryParameters: {"_limit": 5});
                                            final users = response.data.as_array().cloned().unwrap_or_default();
                                            setState(() {
                                                self.users = users;
                                                self.loading = false;
                                            });
                                        } catch (e) {
                                            setState(() {
                                                self.error = "${e}";
                                                self.loading = false;
                                            });
                                        }
                                    },
                                    child: const Text("Load users"),
                                ),
                                const SizedBox(width: 12),
                                if (self.loading) const CircularProgressIndicator(),
                            ],
                        ),
                        if (self.error.isNotEmpty)
                            Padding(
                                padding: EdgeInsets.only(top: 8),
                                child: Text(self.error, style: TextStyle(color: Colors.red)),
                            ),
                        if (self.users.isNotEmpty)
                            SingleChildScrollView(
                                scrollDirection: Axis.horizontal,
                                child: DataTable(
                                    columns: <Widget>[
                                        DataColumn(label: const Text("Name")),
                                        DataColumn(label: const Text("City")),
                                        DataColumn(label: const Text("Id"), numeric: true),
                                    ],
                                    rows: <Widget>[
                                        for (user in self.users)
                                            DataRow(cells: <Widget>[
                                                DataCell(Text(field(user, "name"))),
                                                DataCell(Text(city(user))),
                                                DataCell(Text(field(user, "id"))),
                                            ]),
                                    ],
                                ),
                            ),

                        // ---------------------------------------------------------
                        // Picking an image and a file.
                        // ---------------------------------------------------------
                        const SizedBox(height: 24),
                        const Text("Pickers", style: TextStyle(fontSize: 20)),
                        const SizedBox(height: 8),
                        Row(
                            children: <Widget>[
                                OutlinedButton(
                                    onPressed: () async {
                                        final picker = ImagePicker();
                                        final image = await picker.pickImage(source: ImageSource.gallery, maxWidth: 1200);
                                        if let Some(image) = image {
                                            setState(() { self.photo = Some(image.path); });
                                        }
                                    },
                                    child: const Text("Photo"),
                                ),
                                const SizedBox(width: 8),
                                OutlinedButton(
                                    onPressed: () async {
                                        final picker = ImagePicker();
                                        final image = await picker.pickImage(source: ImageSource.camera);
                                        if let Some(image) = image {
                                            setState(() { self.photo = Some(image.path); });
                                        }
                                    },
                                    child: const Text("Camera"),
                                ),
                                const SizedBox(width: 8),
                                OutlinedButton(
                                    onPressed: () async {
                                        final result = await FilePicker.platform.pickFiles(allowMultiple: false);
                                        if let Some(result) = result {
                                            final name = result.files.first.name;
                                            setState(() { self.file = name; });
                                        }
                                    },
                                    child: const Text("File"),
                                ),
                            ],
                        ),
                        if (self.file.isNotEmpty)
                            Padding(padding: EdgeInsets.only(top: 8), child: Text("Picked: ${self.file}")),
                        if (self.photo != null)
                            Padding(
                                padding: EdgeInsets.only(top: 12),
                                child: ClipRRect(
                                    borderRadius: BorderRadius.circular(12),
                                    child: Image.file(self.photo.clone().unwrap(), height: 200, fit: BoxFit.cover),
                                ),
                            ),

                        // ---------------------------------------------------------
                        // A download with progress.
                        // ---------------------------------------------------------
                        const SizedBox(height: 24),
                        const Text("Download", style: TextStyle(fontSize: 20)),
                        const SizedBox(height: 8),
                        TextButton(
                            onPressed: () async {
                                final target = temp_file("crust-download.jpg");
                                setState(() { self.download = Some(0.0); self.saved_to = String::new(); });
                                final dio = Dio();
                                try {
                                    await dio.download(
                                        "https://picsum.photos/seed/download/1200/800",
                                        target.clone(),
                                        onReceiveProgress: (count, total) {
                                            setState(() {
                                                self.download = if total > 0 {
                                                    Some(count as f32 / total as f32)
                                                } else {
                                                    Some(0.0)
                                                };
                                            });
                                        },
                                    );
                                    setState(() {
                                        self.download = None;
                                        self.saved_to = target;
                                    });
                                } catch (e) {
                                    setState(() { self.download = None; self.error = "${e}"; });
                                }
                            },
                            child: const Text("Download a photo"),
                        ),
                        if (self.download != null)
                            LinearProgressIndicator(value: self.download.unwrap_or(0.0)),
                        if (self.saved_to.isNotEmpty) Text("Saved to ${self.saved_to}"),
                        const SizedBox(height: 32),
                    ],
                ),
            );
        }
    }
}

/// One field of a JSON object as text (`user["name"]` without the quotes).
fn field(user: &Json, key: &str) -> String {
    match &user[key] {
        Json::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn city(user: &Json) -> String {
    field(&user["address"], "city")
}

/// A writable path for downloads, inside the app's own storage.
fn temp_file(name: &str) -> String {
    paths::ensure_directory(paths::temporary_directory()).join(name).to_string_lossy().into_owned()
}
