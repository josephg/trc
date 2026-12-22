// Attributes, docs and comments in all places around `mod x;`.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
/// Docs.
#[allow(dead_code)]
// a comment
#[doc = "more"] pub(crate) mod a ;
/** block docs */ mod /* here */ b /* and here */ ; mod c; mod d { pub mod e; } mod f
;
fn main() { p(a::n()); p(b::n()); p(c::n()); p(d::e::n()); p(f::n()); }
