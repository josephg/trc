extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: i32) { unsafe { putchar(c + 48); } }
mod foo { macro_rules! m { ($f:ident) => { pub fn $f() -> i32 { 4 } } } m!(f); }
fn main() {
    p(foo::f()); let x = 1;
    macro_rules! both { ($e:expr) => { fn q() -> i32 { 5 } let y = x + q(); p(y + $e); } }
    let x = 2; both!(x);
    { macro_rules! m { ($y:ident) => { p(x); let $y = 3; } } let x = 7; m!(z); p(z + x - 3); }
    let r = { macro_rules! t { () => {{ struct S(i32); let s = S(x); s.0 }} } let x = 9; t!() + x - 9 }; p(r);
    'a: loop { macro_rules! br { () => { fn u() {} u(); break 'a; } } br!(); }
}
