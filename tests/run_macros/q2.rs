extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } }
trait Me { fn me(self) -> i32; } impl Me for i32 { fn me(self) -> i32 { self + 1 } }
mod p1 { use super::*; macro_rules! m { (1000) => { 1 }; ($x:tt) => { 2 } }
    pub fn run() { out(m!(1_000)); out(m!(1000)); }
}
mod p3 { use super::*; macro_rules! m { ("a") => { 1 }; ($x:tt) => { 2 } }
    pub fn run() { out(m!("\x61")); out(m!("a")); }
}
mod p4 { use super::*; macro_rules! m { (0x10) => { 1 }; ($x:tt) => { 2 } }
    pub fn run() { out(m!(0x10)); out(m!(16)); out(m!(0X10)); }
}
mod p5 { use super::*; macro_rules! m { (123456789) => { 1 }; ($x:tt) => { 2 } }
    pub fn run() { out(m!(123456789)); out(m!(1234567890)); }
}
mod p8 { use super::*; macro_rules! m { ($(pub)? $i:ident) => { 1 } }
    pub fn run() { out(m!(x)); }
}
mod p11 { use super::*; macro_rules! m { ($v:vis) => { 1 } }
    pub fn run() { out(m!(pub)); }
}
mod p15 { use super::*; struct S { a: i32 } macro_rules! m { ($p:path, $e:expr) => { match $e { $p { a } => a } } }
    pub fn run() { out(m!(S, S { a: 3 })); }
}
mod p16 { use super::*; struct S(i32); macro_rules! m { ($p:path, $e:expr) => { match $e { $p(a) => a } } }
    pub fn run() { out(m!(S, S(3))); }
}
mod p17 { use super::*; struct S(i32); macro_rules! m { ($p:path, $e:expr) => { $p($e).0 } }
    pub fn run() { out(m!(S, 3)); }
}
mod p18 { use super::*; macro_rules! m { ($x:expr) => { $x } }
    pub fn run() { out(match 1 { 1 => m!{1} -3, _ => 0 }); let x = m!{1} -3; out(x); }
}
mod p19 { use super::*; macro_rules! m { ($x:expr) => { $x; } }
    pub fn run() { m!{1} -3; out(4); }
}
mod p20 { use super::*; macro_rules! m { () => { stringify!($y) } }
    pub fn run() { strs(m!()); }
}
mod p21 { use super::*; macro_rules! m { () => { macro_rules! n { ($y:expr) => { $y + 1 } } } } m!();
    pub fn run() { out(n!(3)); }
}
mod p23 { use super::*; macro_rules! n { () => { 1 } } macro_rules! n { () => { 2 } }
    pub fn run() { out(n!()); }
}
mod p37 { use super::*; 
    pub fn run() { assert_eq!(D(1).v(), 1); out(2); assert_eq!(D(1).v(), 1, "x"); assert!(D(3).v() == 3); ch(65); assert_ne!(D(1).v(), D(2).v()); ch(66); }
}
mod p38 { use super::*; fn f() { assert_eq!(D(1).v(), 1) }
    pub fn run() { f(); let d = D(9); { assert_eq!(D(1).v(), 1) } ch(65); if matches!(D(4).v(), 4) { ch(66); } let x = matches!(D(5).v(), 5) && matches!(D(6).v(), 6); ch(67); match matches!(D(7).v(), 7) { _ => ch(68) } }
}
mod p39 { use super::*; fn f() -> bool { let d = D(9); matches!(D(d.v()).v(), 4) }
    pub fn run() { out(f() as i32); }
}
mod p40 { use super::*; fn f() { let d = D(8); assert!(D(1).v() == 1) }
    pub fn run() { f(); }
}
mod p41 { use super::*; fn f() { let d = D(8); assert_ne!(D(1).v(), 2, "a {}", D(3).v()) }
    pub fn run() { f(); }
}
mod p45 { use super::*; macro_rules! m { ($l:literal) => { 1 }; ($($t:tt)*) => { 2 } }
    pub fn run() { out(m!(-1)); out(m!(x)); out(m!(1 1)); }
}
mod p46 { use super::*; macro_rules! a { ($l:lifetime) => { b!($l) } } macro_rules! b { ('x) => { 1 }; ($l:lifetime) => { 2 } }
    pub fn run() { out(a!('x)); out(a!('y)); }
}
mod p47 { use super::*; macro_rules! a { ($l:ident) => { b!($l) } } macro_rules! b { (x) => { 1 }; ($l:ident) => { 2 } }
    pub fn run() { out(a!(x)); out(a!(y)); }
}
mod p48 { use super::*; macro_rules! a { ($l:literal) => { b!($l) } } macro_rules! b { (1) => { 1 }; ($l:expr) => { 2 } }
    pub fn run() { out(a!(1)); out(a!(2)); }
}
mod p49 { use super::*; macro_rules! a { ($l:tt) => { b!($l) } } macro_rules! b { (1) => { 1 }; ($l:expr) => { 2 } }
    pub fn run() { out(a!(1)); out(a!(2)); }
}
fn main() {
    p1::run(); ch(10);
    p3::run(); ch(10);
    p4::run(); ch(10);
    p5::run(); ch(10);
    p8::run(); ch(10);
    p11::run(); ch(10);
    p15::run(); ch(10);
    p16::run(); ch(10);
    p17::run(); ch(10);
    p18::run(); ch(10);
    p19::run(); ch(10);
    p20::run(); ch(10);
    p21::run(); ch(10);
    p23::run(); ch(10);
    p37::run(); ch(10);
    p38::run(); ch(10);
    p39::run(); ch(10);
    p40::run(); ch(10);
    p41::run(); ch(10);
    p45::run(); ch(10);
    p46::run(); ch(10);
    p47::run(); ch(10);
    p48::run(); ch(10);
    p49::run(); ch(10);
}
