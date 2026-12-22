extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } }
trait Me { fn me(self) -> i32; } impl Me for i32 { fn me(self) -> i32 { self + 1 } }
mod p0 { use super::*; macro_rules! w { ($i:ident in $e:expr => $b:block) => { { let mut $i = 0; while $i < $e { $b $i += 1; } } } }
    pub fn run() { w!(i in 3 => { out(i); if i == 1 { i += 1; continue; } }); }
}
mod p1 { use super::*; macro_rules! w { ($i:ident $e:expr) => { { $e $i += 1; } } }
    pub fn run() { let mut i = 1; w!(i if i == 1 { i += 5; }); out(i); }
}
mod p2 { use super::*; macro_rules! w { ($e:expr, $($t:tt)*) => { { $e $($t)* } } }
    pub fn run() { let mut i = 1; w!(if i == 1 { i += 5; }, i += 1;); out(i); out(w!(i, .me())); out(w!({ i }, .me())); }
}
mod p3 { use super::*; macro_rules! w { ($e:block $($t:tt)*) => { { $e $($t)* } } }
    pub fn run() { let mut i = 1; w!({ i += 5; } i += 1;); out(i); out(w!({ i } .me())); }
}
mod p4 { use super::*; macro_rules! w { ($e:expr, $f:expr) => { { $e; $f } } }
    pub fn run() { out(w!(1, 2)); out(w!({ 1 }, { 2 }) + 1); }
}
mod p5 { use super::*; macro_rules! w { ($($e:expr),*) => { { $($e;)* } } }
    pub fn run() { w!(out(1), if true { out(2) } else { }, { out(3) }); }
}
mod p6 { use super::*; macro_rules! w { ($($e:expr),*) => { { $($e);* } } }
    pub fn run() { out(w!(1, if true { 2 } else { 4 }, { 3 })); w!(out(1), out(2)); }
}
mod p7 { use super::*; macro_rules! w { ($e:expr) => { if $e { 1 } else { 2 } } } struct S { x: bool }
    pub fn run() { out(w!(S { x: true }.x)); out(w!(1 < 2)); out(w!({ false })); }
}
mod p8 { use super::*; macro_rules! w { ($e:expr) => { match $e { S { x } => x as i32 } } } struct S { x: bool }
    pub fn run() { out(w!(S { x: true })); }
}
mod p9 { use super::*; macro_rules! w { ($e:expr) => { while $e { break; } } } struct S { x: bool }
    pub fn run() { w!(S { x: true }.x); }
}
mod p10 { use super::*; macro_rules! w { ($p:pat = $e:expr) => { if let $p = $e { 1 } else { 0 } } } struct S { x: i32 }
    pub fn run() { out(w!(S { x: 1 | 2 } = S { x: 2 })); out(w!(S { x: 1 } = S { x: 2 })); out(w!(1..=4 = 3)); }
}
mod p13 { use super::*; macro_rules! w { ($e:expr) => { { let a = 1; let r = $e; r + a } } }
    pub fn run() { let a = 10; out(w!(a)); out(w!(w!(a) + a)); out(w!({ let a = a * 2; w!(a) })); }
}
mod p14 { use super::*; macro_rules! w { ($e:expr) => { (|a: i32| a + $e)(1) } }
    pub fn run() { let a = 10; out(w!(a)); out(w!(w!(a))); }
}
mod p15 { use super::*; macro_rules! w { ($x:ident, $e:expr) => { (|$x: i32| a + $e)(1) } }
    pub fn run() { let a = 10; out(1); }
}
mod p16 { use super::*; macro_rules! w { ($x:ident, $e:expr) => { (|$x: i32| $e)(1) } }
    pub fn run() { let a = 10; out(w!(a, a + 1)); out(w!(b, a + b)); }
}
mod p17 { use super::*; macro_rules! w { ($x:ident) => { let y = $x; let $x = y + 1; out(y); } }
    pub fn run() { let y = 1; w!(y); out(y); w!(y); out(y); }
}
mod p18 { use super::*; macro_rules! a { ($x:ident) => { b!($x, t) } } macro_rules! b { ($x:ident, $y:ident) => { let $y = $x * 2; let t = 100; out($y + t); let $x = $y; } }
    pub fn run() { let t = 3; a!(t); out(t); }
}
mod p19 { use super::*; 
    pub fn run() { let x = 1; macro_rules! g { () => { x } } let x = 2; out(g!()); { let x = 3; out(g!()); macro_rules! g { () => { x + 10 } } let x = 4; out(g!()); } out(g!()); }
}
mod p20 { use super::*; 
    pub fn run() { let mut x = 1; macro_rules! inc { ($e:expr) => { { x += $e; x } } } let y = inc!(2); { let x = 50; out(inc!(x)); } out(x); out(y); }
}
mod p21 { use super::*; 
    pub fn run() { macro_rules! f { ($n:expr) => { if $n > 0 { out($n); g!($n) } } } macro_rules! g { ($n:expr) => { out($n + 100) } } f!(1); }
}
mod p23 { use super::*; macro_rules! m { ($s:expr) => { $s.0 } } struct S(i32); impl S { fn g(&self) -> i32 { macro_rules! h { () => { self.0 } } h!() } fn k(&self) -> i32 { macro_rules! h { ($s:ident) => { $s.0 } } h!(self) } fn l(self) -> i32 { m!(self) } }
    pub fn run() { out(S(1).g()); out(S(2).k()); out(S(3).l()); }
}
mod p24 { use super::*; macro_rules! meth { ($s:ident, $n:ident, $b:expr) => { fn $n(&$s) -> i32 { $b } } } struct S(i32); impl S { meth!(self, f, self.0 + 1); }
    pub fn run() { out(S(4).f()); }
}
mod p26 { use super::*; macro_rules! arr { ($($x:expr),* $(,)?) => { [$($x),*] }; ($x:expr; $n:expr) => { [$x; $n] } }
    pub fn run() { let a = arr![1, 2, 3,]; let b = arr![7; 2 + 1]; out(a.len() as i32 + b[2]); let e: [i32; 0] = arr![]; out(e.len() as i32); }
}
mod p27 { use super::*; macro_rules! mx { ($x:expr) => { $x }; ($x:expr, $($y:expr),+) => { { let a = $x; let b = mx!($($y),+); if a > b { a } else { b } } } }
    pub fn run() { out(mx!(3, 9, 4)); let (a, b) = (5, 6); out(mx!(a, b, a + b, a * b, b - a)); }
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
    p13::run(); ch(10);
    p14::run(); ch(10);
    p15::run(); ch(10);
    p16::run(); ch(10);
    p17::run(); ch(10);
    p18::run(); ch(10);
    p19::run(); ch(10);
    p20::run(); ch(10);
    p21::run(); ch(10);
    p23::run(); ch(10);
    p24::run(); ch(10);
    p26::run(); ch(10);
    p27::run(); ch(10);
}
