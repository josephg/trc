// `pub(in path)` where the path goes through imports, which rustc allows only in what macros make.
extern "C" { fn putchar(c: i32) -> i32; }
macro_rules! items { ($($i:item)*) => { $($i)* } }
mod w { pub mod v { pub mod a { items! {
    pub(in crate::a) fn f() -> i32 { 1 }
    pub(in super::super::super::w::v) const K: i32 = 2;
    pub struct S { pub(in crate::a) x: i32 }
    pub struct T(pub(in crate::a) i32);
    impl S { pub(in crate::a) fn get(&self) -> i32 { self.x } }
    pub mod b { pub(in crate::a::b) fn g() -> i32 { 3 } pub fn h() -> i32 { g() } }
} pub fn sum() -> i32 { f() + K + S { x: 1 }.get() + T(1).0 + b::h() } } } pub use self::v::*; }
use w::a;
fn main() { unsafe { putchar(48 + a::sum()); } }
