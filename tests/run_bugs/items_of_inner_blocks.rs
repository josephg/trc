// Items in blocks within a body, also those that macros make: each block has names of its own, of variables too.
trait Say { fn say(&self) -> String; }
macro_rules! lazy { ($name:ident, $v:expr) => {{ static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new($v); fn $name() -> u32 { N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) } $name() + $name() }} }
macro_rules! by { ($t:ident: $($d:literal)*) => { $({ const D: $t = $d; fn q(x: $t) -> $t { x / D } println!("{} {}", q(100), D); })* } }
fn generic<T: std::fmt::Debug>(t: T) -> String {
    let a = { #[derive(Debug)] struct S(u8); format!("{:?} {t:?}", S(1)) };
    let b = { struct S { x: u8 } impl Say for S { fn say(&self) -> String { format!("S {}", self.x) } } S { x: 2 }.say() };
    let c = if a.len() > 3 { use std::fmt::Write; let mut s = String::new(); write!(s, "{b}").unwrap(); s } else { enum E { A, B } use E::*; match A { A => "a", B => "b" }.into() };
    a + &b + &c
}
fn f() -> u8 { 1 }
fn main() {
    println!("{} {}", lazy!(go, 5), lazy!(go, 7));
    by!(u8: 3 7); by!(i64: 9);
    println!("{}", generic("x"));
    println!("{}", { fn f() -> u8 { 2 } { fn g() -> u8 { f() + 10 } g() + f() } } + f());
    let y = 5; { const Y: i32 = 6; let y = y + Y; println!("{y}"); { const Y: i32 = 7; println!("{}", y + Y) } println!("{}", y + Y) }
    let close = |n: i32| { fn twice(n: i32) -> i32 { n * 2 } twice(n) + y }; println!("{}", close(4));
    for i in 0..2 { static mut C: i32 = 0; let c = unsafe { C += i + 1; C }; println!("{c}"); }
    mod_and_use();
}
fn mod_and_use() { { mod m { pub fn x() -> u8 { 9 } pub mod n { pub fn y() -> u8 { super::x() + 1 } } } use m::n; println!("{} {}", m::x(), n::y()); } }
