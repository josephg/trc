// Private consts and statics behind public ones; private types in public tables of the module.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    const N: usize = 3;
    pub const M: usize = N * 2;
    pub static T: [i64; M] = [K; M];
    const K: i64 = 4;
    struct Row { a: i64, b: &'static str }
    static ROWS: [Row; 2] = [Row { a: 1, b: "x" }, Row { a: 2, b: "yz" }];
    pub fn rows() -> i64 { let mut s = 0; for i in 0..2 { s = s * 10 + ROWS[i].a * ROWS[i].b.len() as i64; } s }
    pub struct S { v: i64 }
    impl S { pub const ONE: S = S { v: 1 }; const TWO: S = S { v: 2 }; pub fn v(&self) -> i64 { self.v * Self::TWO.v } }
    static mut COUNT: i64 = 0;
    pub fn count() -> i64 { unsafe { COUNT += 1; COUNT } }
}
fn main() { p(a::T[5]); p(a::M as i64); p(a::rows()); p(a::S::ONE.v()); a::count(); p(a::count()); }
