// `cfg_attr` may bring the path, and one that is off brings nothing.
// flags: --cfg on
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg_attr(on, path = "yes.rs")] mod a;
#[cfg_attr(not(on), path = "nowhere.rs")] mod b;
#[cfg_attr(on, path = "yes2.rs")] #[cfg_attr(not(on), path = "nowhere.rs")] mod c;
#[cfg_attr(all(on, any(not(on), true)), allow(dead_code), path = "yes3.rs", cfg(on))] mod d;
#[cfg_attr(on, cfg_attr(on, path = "yes4.rs"))] mod e;
#[cfg_attr(on, path = "dir")] mod i { pub mod a; #[cfg_attr(on, path = "o.rs")] pub mod b; }
fn main() { p(a::n()); p(b::n()); p(c::n()); p(d::n()); p(e::n()); p(i::a::n()); p(i::b::n()); }
