// `}` in column 0 inside what is off, for compilers that cut the source there.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg(off)]
fn f() {
    nope()
}
fn g() -> i64 {
    1
}
#[cfg(off)]
mod m {
fn a() {
}
fn b() {
}
}
#[cfg(off)]
fn h() -> i64 {
    0
}
#[cfg(not(off))]
fn h() -> i64 {
    2
}
mod n {
#[cfg(off)]
pub fn i() -> i64 {
0
}
#[cfg(not(off))]
pub fn i() -> i64 {
3
}
#[cfg(off)]
pub mod o {
}
pub mod o {
}
}
fn main() {
p(g()); p(h()); p(n::i());
}
