struct V<T>(fn(*mut T)); struct R<T: std::ops::Deref>(V<T::Target>); fn main() {}
