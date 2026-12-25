trait Tr<T> {}
fn f<T>() -> dyn Tr<T> where dyn Tr<T>: Sized { 42 }
fn main() {}
