// E0277
trait L { fn s(&self) where Self: Sized {} } fn h<T: ?Sized + L>(t: &T) { t.s(); } fn main() {}
