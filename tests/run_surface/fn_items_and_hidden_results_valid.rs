trait Id { type This; } impl<T> Id for T { type This = T; } fn to<T>(x: T) -> <T as Id>::This { x } fn fo<'a>() -> &'a u32 { &1 } fn ba<R, T: FnOnce() -> R>(t: T, x: R) -> R { t() }
fn mi<T>(x: Vec<T>) -> impl Id<This = Vec<T>> { let x = to(mi(x)); x.len(); x }
fn mj<T>(x: Vec<T>) -> impl Id<This = Vec<T>> { x }
fn mn<'a, 'b>(x: &'a u32, y: &'b u32) -> (&'a u32, &'b u32) { (ba(fo, x), ba(fo, y)) }
fn main() {}
