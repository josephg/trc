// A `}` in column 0 within the arguments of a macro or a string is no place to cut: everything is done again in one piece.
extern "C" { fn putchar(c: i32) -> i32; }
fn say(n: i32) { if n >= 10 { say(n / 10); } unsafe { putchar(48 + n % 10); } }
pub fn g1() -> i32 {
    11
}
macro_rules! module {
    ($m:ident { $($t:tt)* }) => { pub mod $m { $($t)* } };
}
module! { made {
pub fn f() -> i32 {
    super::g1() + inner::g()
}
module! { inner {
pub fn g() -> i32 {
    100
}
}
}
}
}
const TEXT: &str = "a
}
b";
fn main() {
    say(made::f()); say(TEXT.len() as i32);
}
