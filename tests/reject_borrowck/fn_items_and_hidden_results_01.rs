// lifetime
trait Id { type This; } impl<T> Id for T { type This = T; } fn to<T>(x: T) -> <T as Id>::This { x } fn fo<'a>() -> &'a u32 { &1 } fn ba<R, T: FnOnce() -> R>(t: T, x: R) -> R { t() }
fn mk<'a>(x: &'a u8, n: u8) -> impl Id<This = &'a u8> { if n == 0 { return x; } let y: &'static u8 = to(mk(x, 0)); y } //~ ERROR
fn main() {}
