trait B {} struct Fat<T: ?Sized> { a: isize, p: T }
fn f(x: &mut Fat<dyn B>, z: Box<dyn B>) { x.p = *z; }
fn main() {}
