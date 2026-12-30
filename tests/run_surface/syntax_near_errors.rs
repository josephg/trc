// edition: 2024
// Right programs beside those that syntax checks refuse.
#![allow(unused)]
trait T { fn a(&self, b: u8, _: &str) -> u8 where Self: Sized; }
type A = Vec<Vec<u8>>;
type Of<X> = Option<X>;
struct S { a: u8, #[allow(dead_code)] b: u8 }
impl T for S { fn a(&self, #[allow(unused_variables)] b: u8, #[cfg(any())] c: u8, _: &str) -> u8 where Self: Sized { self.a } }
fn all<'a, X, const N: usize>(x: &'a X) -> impl Sized + use<'a, X, N> { (x, N) }
fn none() -> impl Copy + use<> { 1 }
impl S { fn with<Y>(&self, y: Y) -> impl Sized + use<Y> { y } }
fn matched(x: &u8) -> u8 {
    match x { &1 => 1, &(2..=3) => 2, 4..=5 => 3, &b'a' => 4, _ => 5 }
}
unsafe extern "C" { fn printf(format: *const i8, ...) -> i32; }
fn main() {
    let o = Some(1);
    if (o.is_none() || o.is_some()) && let Some(x) = o && x > 0 { println!("{x}"); }
    if o.is_some() && matched(&1) == 1 || false { println!("or"); }
    while let Some(x) = o && x > 0 { break; }
    let s = S { #[cfg(any())] a: 3, #[allow(unused)] a: 1, b: 2 };
    match s.a {
        #[allow(unused)]
        1 => {}
        #[cfg(any())]
        2 => {}
        _ => {}
    }
    #[allow(unused)]
    { let y = 1; }
    #[allow(unused)]
    let z = [matched(&2), matched(&3), matched(&4), matched(&97), matched(&9)];
    println!("{z:?} {}", s.a(1, ""));
    let _ = (all::<_, 3>(&1), none(), s.with(1));
    { #![allow(unused)] }
}
