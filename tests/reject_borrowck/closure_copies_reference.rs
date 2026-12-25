// E0373
// Where any type is taken the reference is copied, so the closure has the variable by reference.
fn id<T>(_: T) -> usize { 1 }
fn copied<'a>(s: &'a str) -> Box<dyn Fn() -> usize + 'a> { Box::new(|| id(s)) } //~ ERROR
fn main() { copied("a")(); }
