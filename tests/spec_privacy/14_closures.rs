// Closures see what the fn around them sees, wherever they are called.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub struct S { v: i64, w: (i64, i64) }
    impl S { pub fn new() -> S { S { v: 1, w: (2, 3) } } fn private(&self) -> i64 { self.v + self.w.0 } pub fn with<F: Fn(i64) -> i64>(&self, f: F) -> i64 { f(self.private()) } }
    pub fn run() -> i64 { let mut s = S::new(); { let mut c = |k: i64| { s.v += k; s.w.1 *= k; }; c(4); c(5); } crate::twice(|x| s.private() + x + s.w.1) }
    pub fn getter() -> fn(&S) -> i64 { |s| s.v * 100 }
    pub fn method() -> fn(&S) -> i64 { S::private }
}
fn twice<F: Fn(i64) -> i64>(f: F) -> i64 { f(1) + f(2) }
fn main() { let s = a::S::new(); p(s.with(|x| x * 2)); p(a::run()); p((a::getter())(&s)); p((a::method())(&s)); }
