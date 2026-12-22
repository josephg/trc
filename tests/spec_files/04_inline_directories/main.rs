// Inline modules add their names to the directory in which files are looked for, in the root, in x.rs and in x/mod.rs.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod i {
    pub mod f;
    pub mod j {
        pub mod f;
        pub fn here() -> i64 { f::n() * 10 }
    }
}
mod x;
mod y;
fn main() { p(i::f::n()); p(i::j::f::n()); p(i::j::here()); p(x::i::f::n()); p(x::i::j::k::f::n()); p(y::i::f::n()); p(y::i::j::k::f::n()); }
