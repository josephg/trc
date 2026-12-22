// `pub(self)`, `pub(super)`, `pub(in ..)` and `pub(crate)` on items, fields, methods, consts and imports.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub mod b {
        pub(self) fn own() -> i64 { 1 }
        pub(super) fn up() -> i64 { own() + 1 }
        pub(in crate::a) fn in_a() -> i64 { 3 }
        pub(in super::super) fn in_root() -> i64 { 4 }
        pub(crate) fn in_crate() -> i64 { 5 }
        pub(in self) fn in_self() -> i64 { 6 }
        pub struct S { pub(self) o: i64, pub(super) u: i64, pub(in crate::a) a: i64, pub(crate) c: i64 }
        impl S {
            pub(super) const K: i64 = 7;
            pub fn new() -> S { S { o: in_self(), u: 2, a: 3, c: 4 } }
            pub(super) fn get(&self) -> i64 { self.o }
            pub(in crate::a) fn get2(&self) -> i64 { self.o * 2 }
            pub(crate) fn get3(&self) -> i64 { self.o * 3 }
        }
        pub mod deep { pub(in crate::a) fn d() -> i64 { super::own() + super::in_self() } pub(super) fn e() -> i64 { 8 } }
        pub fn e() -> i64 { deep::e() }
        pub(super) use self::deep::d as d2;
    }
    pub fn sum() -> i64 { let s = b::S::new(); b::up() + b::in_a() + s.u + s.a + s.get() + s.get2() + b::S::K + b::deep::d() + b::d2() }
    mod sib { pub(super) fn f() -> i64 { super::b::up() + crate::a::b::in_a() + super::b::d2() } }
    pub fn sib() -> i64 { sib::f() }
}
fn main() { p(a::sum()); p(a::sib()); p(a::b::in_root()); p(a::b::in_crate()); p(a::b::e()); let s = a::b::S::new(); p(s.c + s.get3()); }
