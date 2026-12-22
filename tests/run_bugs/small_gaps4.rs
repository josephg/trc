// ABIs by name, impls for associated types, wide raw pointers compared, raw pointers as patterns, `_ | _` in a tuple, discriminants, `as *const T` in a head.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num__(n: i128) { if n < 0 { unsafe { putchar(45); } return num__(-n); } if n >= 10 { num__(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
macro_rules! println { ($s:literal) => { unsafe { putchar(46); } }; ($s:literal, $($e:expr),+) => {{ $( { let v__ = $e; num__(v__ as i128); unsafe { putchar(32); } } )+ unsafe { putchar(10); } }}; }
mod t0 { use super::*;
extern "Rust" fn f(a: i32) -> i32 { a + 1 } unsafe extern "Rust" fn g() -> [u64; 5] { [1; 5] } extern "cdecl" fn c(a: i32) -> i32 { a * 2 } extern "system-unwind" fn d() {} 
trait T { unsafe extern "Rust" fn foo(&self) -> i32; extern "C" fn b() -> i32 { 4 } } impl T for i32 { unsafe extern "Rust" fn foo(&self) -> i32 { *self } }
struct S; impl S { pub extern "Rust" fn n(self) -> i32 { 8 } }
pub fn main() { let p: extern "Rust" fn(i32) -> i32 = f; let q: fn(i32) -> i32 = f; let r: extern "cdecl" fn(i32) -> i32 = c; let u: unsafe extern "Rust" fn() -> [u64; 5] = g; println!("", p(1), q(2), r(3), unsafe { u()[4] }, unsafe { 5.foo() }, i32::b(), S.n()); d(); }
}
mod t1 { use super::*;
trait Int { type T; fn dummy(&self) -> i32 { 3 } } trait NonZero { type N; const K: i32; fn nz(self) -> bool; fn sz() -> i32 { std::mem::size_of::<Self::N>() as i32 } } struct Loc(i32);
impl Int for i32 { type T = i32; } impl Int for i64 { type T = i64; } impl Int for u8 { type T = Loc; } impl<X> Int for [X; 2] { type T = Vc<X>; } struct Vc<X>(X);
impl NonZero for <i32 as Int>::T { type N = u8; const K: i32 = 4; fn nz(self) -> bool { self != 0 } } impl NonZero for <i64 as Int>::T { type N = Self; const K: i32 = 5; fn nz(self) -> bool { self != 0 } }
impl NonZero for <u8 as Int>::T { type N = [Self; 3]; const K: i32 = 6; fn nz(self) -> bool { self.0 != 0 } } impl<X: Copy> NonZero for (<[X; 2] as Int>::T, X) { type N = X; const K: i32 = 7; fn nz(self) -> bool { true } }
impl std::ops::Add for <u8 as Int>::T { type Output = i32; fn add(self, o: Self) -> i32 { self.0 + o.0 } } trait G<A> { fn g(&self, a: A) -> A; } impl G<<i32 as Int>::T> for Loc { fn g(&self, a: i32) -> i32 { a + self.0 } } impl G<<i64 as Int>::T> for Loc { fn g(&self, a: i64) -> <i64 as Int>::T { a * 2 } }
impl Drop for Dr { fn drop(&mut self) { println!("", 99); } } trait Two { type D; } impl Two for [u16; 2] { type D = Dr; } struct Dr;
pub fn main() { println!("", 22i32.nz(), NonZero::nz(0i64), Loc(3).nz(), (Vc(1u8), 2u8).nz(), i32::sz(), i64::sz(), Loc::sz(), <(Vc<u16>, u16)>::sz(), <i32 as NonZero>::K, Loc::K, <(Vc<u16>, u16)>::K, Loc(3) + Loc(4), Loc(5).g(1i32), Loc(5).g(8i64)); let _d = Dr; println!("", <<i32 as Int>::T as NonZero>::K, 1i32.dummy()); }
}
mod t2 { use super::*;
const fn f() -> &'static i32 { &5 } struct N(u8); const fn g() -> &'static [N; 2] { &[N(1), N(2)] } const C: &i32 = f(); static S: &[N; 2] = g(); const fn h() -> &'static u8 { let N(ref x) = N(7); x } const H: &u8 = h(); pub fn main() { println!("", *C, S[1].0, *H); }
}
mod t3 { use super::*;
pub fn main() { let v = [1u8, 2, 3]; let a = "abc" as *const str; let b = "abcd" as *const str; let c: *const [u8] = &v; let d: *const [u8] = &v[..2]; let e: *const [u8] = &v[1..]; let m: *mut [u8] = c as *mut [u8]; println!("", (a == a) as i32, (a == b) as i32, (c == c) as i32, (c != c) as i32, (a <= a) as i32, (a < a) as i32, (c == d) as i32, (c != d) as i32, (d < c) as i32, (c < e) as i32, (e < c) as i32, (d >= c) as i32, (c >= d) as i32, (e > c) as i32, (c <= d) as i32, (m as *const [u8] == c) as i32, (m == m) as i32); }
}
mod t4 { use super::*;
const N: *const u8 = std::ptr::null(); const F: *const u8 = 5 as *const u8; #[derive(PartialEq)] struct W(*const u8, i32); const S: W = W(std::ptr::null(), 4); const R: &&W = &&W(std::ptr::null(), 5); const M: *mut u8 = 7 as *mut u8; fn m(p: *const u8) -> i32 { match p { N => 1, F => 2, _ => 3 } } fn s(w: &W) -> i32 { match w { &S => 1, W(N, 6) => 2, W(F, _) => 3, _ => 4 } } pub fn main() { println!("", m(N), m(F), m(&3)); println!("", s(&S), s(&W(N, 6)), s(&W(F, 6)), s(&W(&2, 4)), match R { R => 1, _ => 2 }, match M { M => 1, _ => 2 }, if let N = N { 1 } else { 2 }, matches!(Some(F), Some(N)) as i32); }
}
mod t5 { use super::*;
enum E { A { f: bool }, B { f: bool } } pub fn main() { if let E::B { .. } = (E::A { f: true }) { unreachable!() } if let E::A { .. } = (E::A { f: true }) { } else { unreachable!() } println!("", 1); }
}
mod t6 { use super::*;
struct P(i32, i32); struct Q { a: i32 } pub fn main() { match (1, (2, 3)) { (a | a, (_, b) | (b, _), ) if b == 2 => println!("", a, b), (_ | _, _ | _) => println!("", 9) } match P(1, 2) { P(_ | _, _ | 3) => println!("", 1) } let [_ | _, x] = [1, 2]; match (Q { a: 2 }) { Q { a: _ | _ } => println!("", x) } }
}
mod t7 { use super::*;
use std::mem::size_of; enum T { V = size_of::<T>() as isize } enum U { A(u32) } enum X { A = size_of::<X>() as isize + 7 } pub fn main() { println!("", T::V as i32, size_of::<T>(), X::A as i32, size_of::<Option<X>>()); }
}
mod t8 { use super::*;
enum Foo { Bar = (|x: i32| { }, 42).1, C = { let f = |a: i32, b: i32| a; 50 }, D } pub fn main() { println!("", Foo::Bar as usize, Foo::C as i32, Foo::D as i32); }
}
mod t9 { use super::*;
fn f(p: *const i32) -> i32 { let a = 5; if p as *const u8 as usize == 4 { return -1; } if &raw const a == p { return 2; } match p as *const u8 as usize { 8 => return 3, _ => {} } while p as *const i32 == p { break; } if const { 5 } == a + 1 { return 9; } 7 }
pub fn main() { println!("", f(4 as *const i32), f(8 as *const i32), f(&3)); }
}
fn main() { t0::main(); t1::main(); t2::main(); t3::main(); t4::main(); t5::main(); t6::main(); t7::main(); t8::main(); t9::main(); }
