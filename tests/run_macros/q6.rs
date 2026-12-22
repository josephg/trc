extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } }
trait Me { fn me(self) -> i32; } impl Me for i32 { fn me(self) -> i32 { self + 1 } }
mod p0 { use super::*; macro_rules! a { ($b:block) => { b!($b * 2) } } macro_rules! b { ($e:expr) => { match 1 { 1 => $e, _ => 0 } } }
    pub fn run() { out(a!({ 3 })); }
}
mod p1 { use super::*; macro_rules! a { ($b:block) => { b!($b) } } macro_rules! b { ($e:block) => { match 1 { 1 => $e.me(), _ => 0 } } }
    pub fn run() { out(a!({ 3 })); }
}
mod p2 { use super::*; macro_rules! a { ($b:block) => { b!($b) } } macro_rules! b { ($e:expr) => { match 1 { 1 => $e.me(), _ => 0 } } }
    pub fn run() { out(a!({ 3 })); }
}
mod p3 { use super::*; macro_rules! a { ($b:pat) => { b!($b) } } macro_rules! b { ($e:pat) => { match &2 { &$e => 1, _ => 0 } } }
    pub fn run() { out(a!(1 | 2)); }
}
mod p4 { use super::*; macro_rules! a { ($b:pat) => { match &2 { &$b => 1, _ => 0 } } }
    pub fn run() { out(a!(1 | 2)); out(a!(1..=3)); }
}
mod p5 { use super::*; macro_rules! a { ($b:pat) => { match 2 { x @ $b => x, _ => 0 } } }
    pub fn run() { out(a!(1 | 2)); out(a!(3 | 4)); }
}
mod p6 { use super::*; macro_rules! a { ($b:pat) => { match (2, 1) { ($b, x) => x, _ => 0 } } }
    pub fn run() { out(a!(1 | 2)); out(a!(3 | 4)); }
}
mod p7 { use super::*; macro_rules! a { ($b:pat) => { match 2 { $b if true => 7, _ => 0 } } }
    pub fn run() { out(a!(1 | 2)); out(a!(3 | 4)); }
}
mod p8 { use super::*; macro_rules! a { ($($b:pat_param)|+) => { match 2 { $($b)|+ if true => 7, _ => 0 } } }
    pub fn run() { out(a!(1 | 2)); out(a!(3 | 4)); }
}
mod p9 { use super::*; macro_rules! a { ($e:expr) => { b!(($e)) } } macro_rules! b { (($e:expr)) => { $e * 2 }; }
    pub fn run() { out(a!(1 + 2)); }
}
mod p10 { use super::*; macro_rules! a { ($e:expr) => { b!([$e + 1] [$e]) } } macro_rules! b { ([$e:expr] [$($f:tt)*]) => { $e * $($f)* } }
    pub fn run() { out(a!(1 + 2)); }
}
mod p11 { use super::*; macro_rules! a { ($t:ty) => { b!($t, W<$t>) } } macro_rules! b { ($t:ty, $u:ty) => { { let x: $u = W(3 as $t); x.0 as i32 } } } struct W<T>(T);
    pub fn run() { out(a!(u8)); }
}
mod p12 { use super::*; macro_rules! a { ($t:ty) => { <$t>::f() } } struct W<T>(T); impl<T> W<T> { fn f() -> i32 { 4 } }
    pub fn run() { out(a!(W<u8>)); }
}
mod p13 { use super::*; macro_rules! a { ($t:ty) => { <$t as Q>::Z } } trait Q { const Z: i32; } impl Q for u8 { const Z: i32 = 6; }
    pub fn run() { out(a!(u8)); }
}
mod p14 { use super::*; macro_rules! a { ($t:ident) => { $t::<u8>::f() } } struct W<T>(T); impl<T> W<T> { fn f() -> i32 { 4 } }
    pub fn run() { out(a!(W)); }
}
mod p15 { use super::*; macro_rules! a { ($p:path) => { $p(3) } } mod z { pub fn q(x: i32) -> i32 { x } pub fn r<T>(x: T) -> T { x } }
    pub fn run() { out(a!(z::q)); out(a!(z::r::<i32>)); }
}
mod p16 { use super::*; macro_rules! a { ($p:path) => { { let x: $p = 3; x as i32 } } }
    pub fn run() { out(a!(u8)); }
}
mod p17 { use super::*; macro_rules! a { ($p:path: $t:ty) => { fn g<T: $p>(x: T) -> i32 { x.w() } impl $p for $t { fn w(&self) -> i32 { 8 } } } } mod z { pub trait R { fn w(&self) -> i32; } } use z::R; a!(z::R: u8);
    pub fn run() { out(g(1u8)); }
}
fn main() {
    p0::run(); ch(10);
    p1::run(); ch(10);
    p2::run(); ch(10);
    p3::run(); ch(10);
    p4::run(); ch(10);
    p5::run(); ch(10);
    p6::run(); ch(10);
    p7::run(); ch(10);
    p8::run(); ch(10);
    p9::run(); ch(10);
    p10::run(); ch(10);
    p11::run(); ch(10);
    p12::run(); ch(10);
    p13::run(); ch(10);
    p14::run(); ch(10);
    p15::run(); ch(10);
    p16::run(); ch(10);
    p17::run(); ch(10);
}
