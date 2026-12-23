// What macros may see and where they may be called; valid programs that were rejected.
#![allow(non_upper_case_globals, dead_code, unused_macro_rules)]
macro_rules! m { () => {}; (t $t:ty) => { $t }; (e $e:expr) => { $e } }
mod foo { pub(crate) use m as bar; }
trait T { foo::bar!(); crate::foo::bar!(); fn a(&self) -> u8; }
struct S { x: foo::bar!(t i32), y: crate::foo::bar!(t i32) }
impl S { foo::bar!(); crate::foo::bar!(); }
impl T for S { crate::fun!(a, 1); }
mod later { #[macro_export] macro_rules! fun { ($n:ident, $v:expr) => { fn $n(&self) -> u8 { $v } } } }
macro_rules! yeet { ($e:expr) => { 0 }; ($e:expr,) => { 1 }; (do yeet $e:expr, foo) => { 2 } }
macro_rules! imp { ($t:ty) => { imp!(impl $t); }; (impl $t:ty) => { fn of_u8(x: $t) -> $t { x } } } imp! { u8 }
macro_rules! rest { ($t:ty) => { 0 }; (impl &) => { 1 } }
macro_rules! bare { ($t:ty) => { 0 }; (?$t:path) => { 1 } }
macro_rules! abi { ($a:literal $b:expr) => { extern $a fn c1(x: u8) -> u8 { x } unsafe extern $b {} extern $b fn c2(x: u8) -> u8 { x } type P = extern $a fn(u8) -> u8; } } abi!("C" "C");
extern "Rust" fn r(x: u8) -> u8 { x + 1 }
trait R { extern "Rust" fn s(&self) -> u8; unsafe extern "Rust" fn u(&self) -> u8; }
impl R for u8 { extern "Rust" fn s(&self) -> u8 { *self } unsafe extern "Rust" fn u(&self) -> u8 { *self + 2 } }
struct C; impl C { #![cfg(any())] fn m(&self) -> bool { false } } impl C { #![cfg(all())] #[cfg(any())] fn m(&self) -> bool { false } fn m(&self) -> bool { true } }
fn y0() -> u32 { static y: u32 = 10; const z: u32 = 5; y & z | 2 }
fn y1() -> u32 { let y; let z: u32; (y, z) = (1, 2); y + z }
fn main() {
    foo::bar!(); crate::foo::bar!(); let s = S { x: crate::foo::bar!(e 3), y: 4 }; assert!(s.x + s.y == 7 && s.a() == 1);
    assert!(yeet!(do yeet 42, foo) == 2 && of_u8(3) == 3 && rest!(impl &) == 1 && bare!(?Sized) == 0);
    let p: P = c1; let q: extern "Rust" fn(u8) -> u8 = r; let f: fn(u8) -> u8 = q; assert!(p(1) + c2(2) + q(3) + f(4) == 12);
    assert!(5u8.s() + unsafe { 6u8.u() } == 13 && C.m() && y0() == 2 && y1() == 3);
    let mut n = 0; for i in 1.. { if i > 3 { break; } n += i; } for i in (n..) { if i > 7 { break; } n += i; } assert!(n == 19);
}
