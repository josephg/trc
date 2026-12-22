//@ a.rs: ; --cfg fast --cfg 'feature="x y"'
#[cfg(fast)] pub fn f() -> i64 { 1 }
#[cfg(not(fast))] pub fn f() -> i64 { 2 }
pub fn g() -> i64 { #[cfg(fast)] let r = 10; #[cfg(not(fast))] let r = 20; r + if cfg!(feature = "x y") { 5 } else { 0 } + if cfg!(slow) { 100 } else { 0 } }
pub fn h<T>(_: T) -> i64 { if cfg!(fast) { 7 } else { 8 } }
#[macro_export] macro_rules! here { () => { { #[cfg(fast)] let r = 1; #[cfg(not(fast))] let r = 2; r } } }
#[macro_export] macro_rules! flag { () => { cfg!(fast) as i64 } }
pub fn own() -> i64 { here!() * 10 + flag!() }
pub struct S { #[cfg(fast)] pub a: i64, #[cfg(not(fast))] pub b: i64 }
//@ main.rs: a io; --cfg slow
fn main() {
    io::n(a::f()); io::n(a::g()); io::n(a::h(1)); io::n(a::here!()); io::n(a::flag!()); io::n(a::own()); io::n(a::S { a: 5 }.a);
    io::n(cfg!(slow) as i64); io::n(cfg!(fast) as i64);
}
//@ expected
1
15
7
2
0
11
5
1
0
