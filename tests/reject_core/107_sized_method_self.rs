// E0277
trait L { fn s(&self) where Self: Sized {} fn g(&self) { self.s() } } fn main() {}
