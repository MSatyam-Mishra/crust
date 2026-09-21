//! Small runtime helpers used by the `flutter!` and `swift!` syntaxes.

/// Formats a value the way Dart's string interpolation does: JSON strings and
/// `null` print without quotes, everything else uses `Display`.
///
/// The `flutter!` macro wraps interpolated expressions in this, so
/// `"Hello, ${response.data["name"]}"` prints `Hello, Ada`, not `Hello, "Ada"`.
#[doc(hidden)]
pub struct DartStr<'a, T>(pub &'a T);

/// JSON values print like Dart's `dynamic`.
#[doc(hidden)]
pub trait DartDisplayViaJson {
    fn dart_display(&self) -> String;
}

impl DartDisplayViaJson for DartStr<'_, serde_json::Value> {
    fn dart_display(&self) -> String {
        match self.0 {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }
}

/// `None` prints as `null`, like a Dart null.
#[doc(hidden)]
pub trait DartDisplayViaOption {
    fn dart_display(&self) -> String;
}

impl<T: std::fmt::Display> DartDisplayViaOption for DartStr<'_, Option<T>> {
    fn dart_display(&self) -> String {
        match self.0 {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        }
    }
}

/// Everything else uses its `Display`.
#[doc(hidden)]
pub trait DartDisplayViaDisplay {
    fn dart_display(&self) -> String;
}

impl<T: std::fmt::Display> DartDisplayViaDisplay for &DartStr<'_, T> {
    fn dart_display(&self) -> String {
        self.0.to_string()
    }
}

/// Dart's `Duration(seconds: 1, milliseconds: 500)`.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn duration(days: u64, hours: u64, minutes: u64, seconds: u64, milliseconds: u64, microseconds: u64) -> std::time::Duration {
    std::time::Duration::from_micros(
        microseconds
            + milliseconds * 1_000
            + seconds * 1_000_000
            + minutes * 60 * 1_000_000
            + hours * 3_600 * 1_000_000
            + days * 86_400 * 1_000_000,
    )
}

/// Dart `List` method names on `Vec`, so `self.items.add(x)` works in `flutter!` code.
pub trait DartListExt<T> {
    /// Dart's `list.add(x)`.
    fn add(&mut self, value: T);
    /// Dart's `list.removeAt(i)`.
    fn remove_at(&mut self, index: usize) -> T;
    /// Dart's `list.removeLast()`.
    fn remove_last(&mut self) -> Option<T>;
}

impl<T> DartListExt<T> for Vec<T> {
    fn add(&mut self, value: T) {
        self.push(value);
    }
    fn remove_at(&mut self, index: usize) -> T {
        self.remove(index)
    }
    fn remove_last(&mut self) -> Option<T> {
        self.pop()
    }
}
