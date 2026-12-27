// lifetime
trait Id { type This; } impl<T> Id for T { type This = T; } fn to<T>(x: T) -> <T as Id>::This { x } fn fo<'a>() -> &'a u32 { &1 } fn ba<R, T: FnOnce() -> R>(t: T, x: R) -> R { t() }
fn mm<'a>(x: &'a u32) -> &'static u32 { ba(fo, x) } //~ ERROR
fn main() {}
