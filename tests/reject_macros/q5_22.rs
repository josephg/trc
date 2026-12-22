extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } }
trait Me { fn me(self) -> i32; } impl Me for i32 { fn me(self) -> i32 { self + 1 } }
fn f(self_: i32) -> i32 { self_ } struct S(i32); impl S { fn g(&self) -> i32 { macro_rules! h { () => { self.0 } } h!() } fn k(&self) -> i32 { macro_rules! h { ($s:ident) => { $s.0 } } h!(self) } fn l(&self) -> i32 { m!(self) } } macro_rules! m { ($s:expr) => { $s.0 } }
fn main() { out(1); }
