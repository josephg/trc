// The textual scope of macros across chunks: definitions, shadowing, ends of modules with and without `#[macro_use]`, macros that
// make macros, exported ones used before their definition, and calls that wait for an import.
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: i32) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n >= 10 { num(n / 10); } unsafe { putchar(48 + n % 10); } }
fn say(n: i32) { num(n); unsafe { putchar(10); } }
macro_rules! val {
    () => { 1 };
}
macro_rules! getter {
    ($n:ident, $v:expr) => { pub fn $n() -> i32 { $v + val!() } };
}
getter! { g1, 10 }
mod a {
getter! { g2, 20 }
macro_rules! val {
    () => { 2 };
}
getter! { g3, 30 }
pub mod b {
macro_rules! val {
    () => { 3 };
}
getter! { g4, 40 }
}
getter! { g5, 50 }
pub fn direct() -> i32 {
    val!()
}
}
getter! { g6, 60 }
pub fn direct() -> i32 {
    val!()
}
#[macro_use]
mod kept {
macro_rules! val {
    () => { 4 };
}
macro_rules! family {
    ($m:ident, $f:ident, $v:expr) => {
        macro_rules! $m { ($n:ident) => { pub fn $n() -> i32 { $v } }; }
        $m!($f);
    };
}
family! { seven, s1, 7 }
}
getter! { g7, 70 }
seven! { s2 }
family! { eight, e1, 8 }
eight! { e2 }
mod user {
use crate::shout;
shout! { loud, 5 }
pub(crate) use self::inner::twice as double;
double! { two }
mod inner {
macro_rules! twice_ {
    ($n:ident) => { pub fn $n() -> i32 { crate::user::loud() * 2 } };
}
pub(crate) use twice_ as twice;
}
}
struct P {
    x: i32,
}
macro_rules! methods {
    ($($n:ident = $v:expr),*) => { impl P { $(fn $n(&self) -> i32 { self.x + $v })* } };
}
methods! { p1 = 1, p2 = 2 }
fn main() {
    say(g1()); say(a::g2()); say(a::g3()); say(a::b::g4()); say(a::g5()); say(g6()); say(g7());
    say(a::direct()); say(direct()); say(val!()); say(kept::s1()); say(s2()); say(e1()); say(e2());
    say(user::loud()); say(user::two());
    let p = P { x: 5 }; say(p.p1()); say(p.p2());
}
mod end {
#[macro_export]
macro_rules! shout {
    ($n:ident, $v:expr) => { pub fn $n() -> i32 { $v * 100 } };
}
}
