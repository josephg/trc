// Derived and hand-written impls of a type with private fields work from outside.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    struct Log(i64);
    impl Drop for Log { fn drop(&mut self) { crate::p(self.0); } }
    pub struct S { l: Log, pub v: i64 }
    impl S { pub fn new(v: i64) -> S { S { l: Log(v), v } } }
    impl Clone for S { fn clone(&self) -> S { S { l: Log(self.l.0 + 1), v: self.v } } }
    #[derive(Clone, Copy)] pub struct C { x: i64 }
    impl C { pub const fn_: C = C { x: 9 }; pub fn x(self) -> i64 { self.x } }
}
#[allow(non_upper_case_globals)]
fn main() { let s = a::S::new(1); let t = s.clone(); p(t.v); drop_it(s); let c = a::C::fn_; let d = c; p(c.x() + d.x()); }
fn drop_it<T>(_t: T) {}
