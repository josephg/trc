trait A { fn f(&self) -> u8 { 1 } } impl A for u8 {}
macro_rules! m { ($t:ty) => { fn g(x: &$t) -> u8 { x.f() } fn h(x: *const $t) -> u8 { unsafe { (*x).f() } } } }
m! { dyn A + Send }
fn main() { println!("{} {}", g(&2u8), h(&3u8 as &(dyn A + Send) as *const (dyn A + Send))); }
