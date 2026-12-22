// E0277
trait L { fn s(&self) where Self: Sized {} } impl L for str {} fn main() { "a".s(); }
