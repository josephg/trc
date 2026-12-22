// E0277
trait Y<T> where T: Y<Self> { fn g(&self) {} } fn main() {}
