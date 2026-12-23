// A crate decides which checks its fns have; for those for overflow in generic and inline ones, the crate that uses them has to agree.
// Expected is what rustc prints without -O (not for --bless): with it rustc also takes the checks out of small fns that it inlines.
//@ with.rs: ; -O -C debug-assertions=on
pub fn plain(a: u8, b: u8) -> u8 { a + b }
#[inline] pub fn inl(a: u8, b: u8) -> u8 { a + b }
#[inline(never)] #[doc(hidden)] pub fn not_inl(a: u8, b: u8) -> u8 { a * b }
pub fn gen<T>(_: T, a: u8, b: u8) -> u8 { a + b }
pub fn closure<T>(_: T, a: u8) -> impl Fn(u8) -> u8 { move |b| a + b }
pub fn tr<T: std::ops::Add<Output = T>>(a: T, b: T) -> T { a + b }
pub fn neg<T>(_: T, a: i8) -> i8 { -a }
pub fn shl(a: u8, n: u32) -> u8 { a << n }
pub fn wide<T>(_: T, a: u128, b: u128) -> u128 { a + b }
pub struct S(pub u8); impl S { pub fn add(&self, b: u8) -> u8 { self.0 + b } } impl std::ops::Add for S { type Output = u8; fn add(self, b: S) -> u8 { self.0 + b.0 } }
#[macro_export] macro_rules! mac { ($a:expr, $b:expr) => { $a + $b } }
pub fn da<T>(_: T, x: bool) -> bool { debug_assert!(x); cfg!(debug_assertions) }
pub fn get<T: Copy>(p: *const T) -> T { unsafe { *p } }
//@ without.rs: ; -O -C debug-assertions=off
pub fn plain(a: u8, b: u8) -> u8 { a + b }
#[inline] pub fn inl(a: u8, b: u8) -> u8 { a + b }
#[inline(never)] #[doc(hidden)] pub fn not_inl(a: u8, b: u8) -> u8 { a * b }
pub fn gen<T>(_: T, a: u8, b: u8) -> u8 { a + b }
pub fn closure<T>(_: T, a: u8) -> impl Fn(u8) -> u8 { move |b| a + b }
pub fn tr<T: std::ops::Add<Output = T>>(a: T, b: T) -> T { a + b }
pub fn neg<T>(_: T, a: i8) -> i8 { -a }
pub fn shl(a: u8, n: u32) -> u8 { a << n }
pub fn wide<T>(_: T, a: u128, b: u128) -> u128 { a + b }
pub struct S(pub u8); impl S { pub fn add(&self, b: u8) -> u8 { self.0 + b } } impl std::ops::Add for S { type Output = u8; fn add(self, b: S) -> u8 { self.0 + b.0 } }
#[macro_export] macro_rules! mac { ($a:expr, $b:expr) => { $a + $b } }
pub fn da<T>(_: T, x: bool) -> bool { debug_assert!(x); cfg!(debug_assertions) }
pub fn get<T: Copy>(p: *const T) -> T { unsafe { *p } }
//@ half.rs: ; -O -C debug-assertions=on -C overflow-checks=off
pub fn plain(a: u8, b: u8) -> u8 { a + b }
#[inline] pub fn inl(a: u8, b: u8) -> u8 { a + b }
#[inline(never)] #[doc(hidden)] pub fn not_inl(a: u8, b: u8) -> u8 { a * b }
pub fn gen<T>(_: T, a: u8, b: u8) -> u8 { a + b }
pub fn closure<T>(_: T, a: u8) -> impl Fn(u8) -> u8 { move |b| a + b }
pub fn tr<T: std::ops::Add<Output = T>>(a: T, b: T) -> T { a + b }
pub fn neg<T>(_: T, a: i8) -> i8 { -a }
pub fn shl(a: u8, n: u32) -> u8 { a << n }
pub fn wide<T>(_: T, a: u128, b: u128) -> u128 { a + b }
pub struct S(pub u8); impl S { pub fn add(&self, b: u8) -> u8 { self.0 + b } } impl std::ops::Add for S { type Output = u8; fn add(self, b: S) -> u8 { self.0 + b.0 } }
#[macro_export] macro_rules! mac { ($a:expr, $b:expr) => { $a + $b } }
pub fn da<T>(_: T, x: bool) -> bool { debug_assert!(x); cfg!(debug_assertions) }
pub fn get<T: Copy>(p: *const T) -> T { unsafe { *p } }
//@ main.rs: with without half ; -O -C debug-assertions=off
use std::hint::black_box as b;
#[cfg(panic = "unwind")] fn one(f: impl Fn() -> u8 + std::panic::UnwindSafe) -> char { match std::panic::catch_unwind(f) { Ok(_) => '-', Err(_) => 'P' } }
#[allow(unused_macros)] macro_rules! all { ($d:ident) => { println!("{} {}", [one(|| $d::plain(b(200), b(100))), one(|| $d::inl(b(200), b(100))), one(|| $d::not_inl(b(20), b(100))), one(|| $d::gen(1, b(200), b(100))), one(|| $d::closure(1, b(200))(b(100))),
    one(|| $d::tr(b(200u8), b(100))), one(|| $d::neg(1, b(-128)) as u8), one(|| $d::shl(b(1), b(9))), one(|| $d::wide(1, b(u128::MAX), b(1)) as u8), one(|| $d::S(b(200)).add(b(100))), one(|| $d::S(b(200)) + $d::S(b(100))),
    one(|| $d::mac!(b(200u8), b(100))), one(|| $d::da(1, b(false)) as u8), one(|| b(200u8) + b(100))].iter().collect::<String>(), $d::da(1, true)); } }
#[cfg(panic = "unwind")] fn all() { std::panic::set_hook(Box::new(|_| {})); all!(with); all!(without); all!(half); }
// What is expected.
#[cfg(not(panic = "unwind"))] fn all() { println!("P-P----P-PP-P- true\n-------------- false\n------------P- true"); }
fn main() {
    all();
    let a = b([1u32; 3]); println!("{}", without::get(unsafe { (a.as_ptr() as *const u8).add(1) } as *const u16));
}
//@ expected
P-P----P-PP-P- true
-------------- false
------------P- true
0
