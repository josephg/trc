// E0277
trait L { fn f(&self) -> usize { std::mem::size_of::<Self>() } } fn main() {}
