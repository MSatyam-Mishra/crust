//! Small runtime helpers used by the `flutter!` and `swift!` syntaxes.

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
