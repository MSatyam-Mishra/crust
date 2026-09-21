//! Tables, data tables and network images.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::time::Duration;

use crust::material::*;
use crust::testing::WidgetTester;

// ---------------------------------------------------------------------------
// Table
// ---------------------------------------------------------------------------

struct Grid;

impl StatelessWidget for Grid {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            Table(
                border: TableBorder.all(Colors.grey, 1),
                columnWidths: [(0, FixedColumnWidth(120))],
                children: <Widget>[
                    TableRow(children: <Widget>[Text("Name"), Text("Age")]),
                    TableRow(children: <Widget>[Text("Ada"), Text("36")]),
                    TableRow(children: <Widget>[Text("Linus"), Text("54")]),
                ],
            )
        }
    }
}

#[test]
fn table_lays_out_rows_and_columns() {
    let tester = WidgetTester::new(MaterialApp::new().home(Scaffold::new().body(Grid)));
    for text in ["Name", "Age", "Ada", "36", "Linus", "54"] {
        assert!(tester.has_text(text), "missing {text}; texts: {:?}", tester.texts());
    }
    let name = tester.find_text("Name").unwrap();
    let age = tester.find_text("Age").unwrap();
    let ada = tester.find_text("Ada").unwrap();
    // The first column is 120 wide, so the second column starts after it.
    assert!(age.left >= 120.0, "second column at {}", age.left);
    // Rows stack vertically.
    assert!(ada.top > name.top, "{ada:?} should be below {name:?}");
    assert!((ada.left - name.left).abs() < 1.0, "columns should line up");
}

// ---------------------------------------------------------------------------
// DataTable
// ---------------------------------------------------------------------------

struct People {
    selected: Rc<RefCell<Vec<bool>>>,
    sort: Rc<RefCell<(usize, bool)>>,
}

impl StatelessWidget for People {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let people = [("Ada", 36), ("Linus", 54), ("Grace", 45)];
        let (sort_column, ascending) = *self.sort.borrow();
        let mut sorted: Vec<(&str, i32)> = people.to_vec();
        sorted.sort_by(|a, b| if sort_column == 0 { a.0.cmp(b.0) } else { a.1.cmp(&b.1) });
        if !ascending {
            sorted.reverse();
        }
        let selected = self.selected.clone();
        let sort = self.sort.clone();
        let rows: Vec<DataRow> = sorted
            .iter()
            .enumerate()
            .map(|(i, (name, age))| {
                let selected = selected.clone();
                let is_selected = selected.borrow()[i];
                DataRow::new(vec![DataCell::new(Text::new(*name)), DataCell::new(Text::new(age.to_string()))])
                    .selected(is_selected)
                    .on_select_changed(move |value| selected.borrow_mut()[i] = value)
            })
            .collect();
        let sort_for_name = sort.clone();
        DataTable::new(
            vec![
                DataColumn::new(Text::new("Name")).on_sort(move |c, asc| *sort_for_name.borrow_mut() = (c, asc)),
                DataColumn::new(Text::new("Age")).numeric(true).on_sort(move |c, asc| *sort.borrow_mut() = (c, asc)),
            ],
            rows,
        )
        .sort_column_index(sort_column)
        .sort_ascending(ascending)
        .into_widget()
    }
}

#[test]
fn data_table_sorts_and_selects() {
    let selected = Rc::new(RefCell::new(vec![false; 3]));
    let sort = Rc::new(RefCell::new((0usize, true)));
    let mut tester = WidgetTester::with_size(
        MaterialApp::new().home(Scaffold::new().body(People { selected: selected.clone(), sort: sort.clone() })),
        crust::geometry::Size::new(500.0, 700.0),
    );

    // Sorted by name, ascending.
    let (ada, grace) = (tester.find_text("Ada").unwrap(), tester.find_text("Grace").unwrap());
    assert!(ada.top < grace.top, "Ada should come first");

    // Tapping a row's checkbox selects it.
    let row = tester.find_text("Ada").unwrap();
    tester.tap_at(crust::geometry::Offset::new(24.0, row.center().dy));
    assert_eq!(selected.borrow().as_slice(), [true, false, false]);

    // Every row shares the table's column positions.
    let names = ["Ada", "Grace", "Linus"].map(|n| tester.find_text(n).unwrap());
    assert!(names.iter().all(|r| (r.left - names[0].left).abs() < 0.5), "name column: {names:?}");
    let ages = ["36", "45", "54"].map(|a| tester.find_text(a).unwrap());
    assert!(ages.iter().all(|r| (r.right() - ages[0].right()).abs() < 0.5), "age column: {ages:?}");
    assert!(ages[0].left > names[0].right(), "the age column follows the name column");

    // Tapping the "Age" heading sorts by age.
    tester.tap_text("Age");
    assert_eq!(*sort.borrow(), (1, true));
    tester.pump();
    let (ada, linus) = (tester.find_text("36").unwrap(), tester.find_text("54").unwrap());
    assert!(ada.top < linus.top, "36 should come before 54");
    // Numeric columns are right-aligned.
    assert!(ada.left > tester.find_text("Ada").unwrap().left);
}

// ---------------------------------------------------------------------------
// PaginatedDataTable
// ---------------------------------------------------------------------------

struct Numbers;

impl StatelessWidget for Numbers {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let rows: Vec<DataRow> = (1..=25)
            .map(|i| DataRow::new(vec![DataCell::new(Text::new(format!("Row {i}")))]))
            .collect();
        PaginatedDataTable::from_rows(vec![DataColumn::new(Text::new("Number"))], rows)
            .header(Text::new("Numbers"))
            .rows_per_page(10)
            .show_checkbox_column(false)
            .into_widget()
    }
}

#[test]
fn paginated_data_table_pages_through_rows() {
    let mut tester = WidgetTester::with_size(
        MaterialApp::new().home(Scaffold::new().body(Numbers)),
        crust::geometry::Size::new(420.0, 900.0),
    );
    assert!(tester.has_text("Row 1"));
    assert!(tester.has_text("Row 10"));
    assert!(!tester.has_text("Row 11"));
    assert!(tester.texts().iter().any(|t| t.contains("1–10 of 25")), "texts: {:?}", tester.texts());

    // The "next page" chevron is the last button in the footer.
    let footer = tester.texts().iter().position(|t| t.contains("1–10 of 25"));
    assert!(footer.is_some());
    let page_text = tester.find_text("1–10 of 25").unwrap();
    tester.tap_at(crust::geometry::Offset::new(page_text.right() + 60.0, page_text.center().dy));
    assert!(tester.has_text("Row 11"), "texts: {:?}", tester.texts());
    assert!(!tester.has_text("Row 10"));
    assert!(tester.texts().iter().any(|t| t.contains("11–20 of 25")));
}

// ---------------------------------------------------------------------------
// Network images
// ---------------------------------------------------------------------------

/// Serves a 2×2 PNG at /image.png after a short delay.
fn image_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let png = {
        let mut pixmap = tiny_skia::Pixmap::new(2, 2).unwrap();
        pixmap.fill(tiny_skia::Color::from_rgba8(0, 128, 255, 255));
        pixmap.encode_png().unwrap()
    };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(stream.try_clone().unwrap()).read_line(&mut line);
            let mut stream = stream;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: image/png\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                png.len()
            );
            let _ = stream.write_all(&png);
        }
    });
    base
}

struct Photo {
    url: String,
}

impl StatelessWidget for Photo {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let url = self.url.clone();
        flutter! {
            Center(
                child: Image.network(
                    url,
                    width: 100,
                    height: 100,
                    loadingBuilder: (context, child, progress) {
                        if (progress == null) {
                            return child;
                        }
                        return const Text("Loading...");
                    },
                    errorBuilder: (context, error, stackTrace) => Text("Failed: ${error}"),
                ),
            )
        }
    }
}

#[test]
fn network_images_load_in_the_background() {
    let base = image_server();
    let mut tester = WidgetTester::new(MaterialApp::new().home(Scaffold::new().body(Photo { url: format!("{base}/image.png") })));
    assert!(tester.has_text("Loading..."), "the loading builder should run first");
    tester.wait_for(Duration::from_secs(10), |t| !t.has_text("Loading..."));
    assert!(tester.texts().is_empty(), "the image replaces the placeholder: {:?}", tester.texts());
}

#[test]
fn failed_network_images_use_the_error_builder() {
    // Nothing listens on this port.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut tester =
        WidgetTester::new(MaterialApp::new().home(Scaffold::new().body(Photo { url: format!("http://127.0.0.1:{port}/x.png") })));
    tester.wait_for(Duration::from_secs(10), |t| t.texts().iter().any(|x| x.starts_with("Failed")));
}
