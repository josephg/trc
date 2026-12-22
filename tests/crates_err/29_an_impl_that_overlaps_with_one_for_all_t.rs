// E0119: an impl that overlaps with one for all types in the other crate
//@ a.rs
pub fn open() {} fn shut() {} pub(crate) fn inner() {} mod m { pub fn f() {} pub struct H; } pub mod o { pub(super) fn sup() {} pub(in crate::o) fn deep() {} pub fn f() {} pub(crate) struct C; }
pub struct S { pub x: i32, y: i32 } impl S { pub fn new() -> S { S { x: 1, y: 2 } } fn hid(&self) {} pub fn pubf(&self) -> i32 { self.y } fn assoc() {} pub(crate) const K: i32 = 1; }
pub struct T(pub i32, u8); pub struct U(pub i32); pub struct Unit; pub enum E { A, B(i32) } struct Priv; pub fn mk() -> T { T(1, 2) }
pub trait Tr { fn go(&self) {} type X; const C: i32 = 1; } pub trait Mark {} pub trait Of<T> {} impl<T: Copy> Mark for T {} impl Of<u8> for S {}
pub static mut SM: i32 = 0; pub static ST: i32 = 1; static HS: i32 = 2; pub const K: i32 = 3; type Al = i32;
macro_rules! hidden { () => { 1 } } #[macro_export] macro_rules! shown { () => { 1 } } #[macro_export] macro_rules! leak { () => { $crate::shut() } }
pub fn need<T: Tr>(_: T) {} pub fn over<T: N>(_: T) -> i32 { T::N - 1 } pub trait N { const N: i32; } mod sealed { pub trait Sealed {} } pub trait Se: sealed::Sealed {}
//@ main.rs: a
#[derive(Clone, Copy)] struct L; impl a::Mark for L {} //~
fn main() {}
