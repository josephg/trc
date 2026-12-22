extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } }
trait Me { fn me(self) -> i32; } impl Me for i32 { fn me(self) -> i32 { self + 1 } }
mod p0 { use super::*; macro_rules! m { ($a:block) => { match 1 { 1 => $a.me(), _ => 0 } } }
    pub fn run() { out(m!({ 3 })); }
}
mod p2 { use super::*; macro_rules! m { ($a:block) => { { $a.me() } } }
    pub fn run() { out(m!({ 3 })); }
}
mod p3 { use super::*; macro_rules! m { ($a:block) => { { $a.me(); 4 } } }
    pub fn run() { out(m!({ 3 })); }
}
mod p5 { use super::*; macro_rules! m { ($a:block) => { $a - 1 } }
    pub fn run() { out(m!({ 3 })); }
}
mod p6 { use super::*; macro_rules! m { ($a:block) => { $a - 1 } }
    pub fn run() { let x = m!({ 3 }); out(x); }
}
mod p7 { use super::*; macro_rules! m { ($a:block) => { $a } }
    pub fn run() { out(m!({ 3 }) + 1); }
}
mod p8 { use super::*; macro_rules! m { ($a:block) => { $a as u8 as i32 } }
    pub fn run() { out(m!({ 3 }) + 1); }
}
mod p10 { use super::*; macro_rules! m { ($a:block) => { if true $a else $a } }
    pub fn run() { out(m!({ 3 }) + 1); }
}
mod p11 { use super::*; macro_rules! m { ($a:block) => { loop $a } }
    pub fn run() { m!({ break }); }
}
mod p12 { use super::*; macro_rules! m { ($a:block) => { { const fn f() -> i32 $a f() } } }
    pub fn run() { out(1); }
}
mod p13 { use super::*; macro_rules! m { ($a:block) => { fn f() -> i32 $a } } m!({ 5 });
    pub fn run() { out(f()); }
}
mod p18 { use super::*; macro_rules! m { ($e:expr) => { { $e; 1 } } }
    pub fn run() { out(m!(if true { 5 } else { 4 })); }
}
mod p20 { use super::*; macro_rules! m { ($e:expr) => { match 1 { 1 => $e.me(), _ => 0 } } }
    pub fn run() { out(m!({ 5 })); }
}
mod p21 { use super::*; macro_rules! m { ($e:expr) => { match 1 { 1 => $e _ => 0 } } }
    pub fn run() { out(m!({ 5 })); }
}
mod p22 { use super::*; macro_rules! m { ($e:block) => { match 1 { 1 => $e _ => 0 } } }
    pub fn run() { out(m!({ 5 })); }
}
mod p24 { use super::*; macro_rules! m { ($a:expr, $b:expr) => { $a == $b } }
    pub fn run() { out(m!(true, 1 < 2) as i32); }
}
mod p26 { use super::*; macro_rules! m { ($a:expr, $b:expr) => { $a..$b } }
    pub fn run() { for i in m!(1, 3) { out(i); } }
}
mod p28 { use super::*; macro_rules! m { ($a:expr) => { $a..=5 } }
    pub fn run() { for i in m!(1 + 1) { out(i); } }
}
mod p29 { use super::*; macro_rules! m { ($a:expr) => { $a = 5 } }
    pub fn run() { let mut x = 1; m!(x); out(x); }
}
mod p30 { use super::*; macro_rules! m { ($a:expr) => { $a += 5 } }
    pub fn run() { let mut x = 1; m!(x); out(x); }
}
mod p31 { use super::*; macro_rules! m { ($a:expr) => { &$a } }
    pub fn run() { out(*m!(3 + 4)); }
}
mod p32 { use super::*; macro_rules! m { ($a:expr) => { !$a } }
    pub fn run() { out(m!(true == false) as i32); }
}
mod p33 { use super::*; macro_rules! m { ($a:expr) => { $a as i64 as i32 } }
    pub fn run() { out(m!(3 + 4) * 2); }
}
mod p34 { use super::*; macro_rules! m { ($a:expr) => { $a? } }
    pub fn run() { out(1); }
}
mod p35 { use super::*; macro_rules! m { ($a:expr) => { return $a } } fn f() -> i32 { m!(3 + 4) }
    pub fn run() { out(f()); }
}
mod p36 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { let c = m!(|x| x + 1); out(c(1)); out(m!(|x: i32| x + 1)(2)); }
}
mod p37 { use super::*; macro_rules! m { ($a:expr) => { $a(4) } }
    pub fn run() { out(m!(|x: i32| x + 1)); }
}
mod p38 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { m!(5) - 1; }
}
mod p39 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { let y = m!(5) - 1; out(y); }
}
mod p41 { use super::*; macro_rules! m { ($a:expr) => { $a; } }
    pub fn run() { m!{ 5 } - 1; }
}
mod p42 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { let y = m!{ 5 } - 1; out(y); }
}
mod p43 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { out(match 1 { 1 => m!{ 5 } - 1, _ => 0 }); }
}
mod p45 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { let x = { m!{ 5 }.me() }; out(x); }
}
mod p46 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { let x = { m!{ 5 } }; out(x); }
}
mod p55 { use super::*; macro_rules! m { ($a:expr) => { for i in $a { out(i); } } }
    pub fn run() { m!(0..3); m!((1..=3)); let k = 2; m!(k - 1..k + 1); }
}
mod p56 { use super::*; macro_rules! m { ($a:expr) => { for i in ($a) { out(i); } } } macro_rules! n { ($a:expr) => { m!($a) } }
    pub fn run() { n!(0..3); n!((1..=3)); }
}
mod p57 { use super::*; macro_rules! m { ($a:expr, $b:expr) => { ($a..$b) } }
    pub fn run() { for i in m!(1, 3) { out(i); } for i in (m!(1, 3)) { out(i); } }
}
mod p58 { use super::*; macro_rules! r { ($a:expr) => { 0..$a } } macro_rules! q { ($($t:tt)*) => { $($t)* } }
    pub fn run() { for i in q!(r!(3)) { out(i); } }
}
mod p59 { use super::*; macro_rules! m { ($s:expr, $a:expr) => { &$s[$a] } }
    pub fn run() { let a = [1, 2, 3, 4]; out(m!(a, 1..3)[1]); out(m!(a, 2..)[1]); out(m!(a, ..2).len() as i32); out(m!(a, ..=2).len() as i32); out(*m!(a, 1)); out(m!(a, ..).len() as i32); }
}
mod p60 { use super::*; macro_rules! r { ($a:expr) => { $a.. } }
    pub fn run() { let a = [1, 2, 3, 4]; out(a[r!(1)][0]); out((&a[r!(2)]).len() as i32); }
}
mod p61 { use super::*; macro_rules! r { () => { .. } }
    pub fn run() { let a = [1, 2, 3, 4]; out((&a[r!()]).len() as i32); }
}
mod p64 { use super::*; macro_rules! m { ($a:expr) => { $a == true } }
    pub fn run() { out(m!((1 < 2)) as i32); }
}
mod p65 { use super::*; macro_rules! m { ($a:expr) => { $a == true } }
    pub fn run() { out(m!({ 1 < 2 }) as i32); }
}
mod p66 { use super::*; macro_rules! m { ($a:expr) => { $a as i32 } }
    pub fn run() { out(m!(1 < 2)); }
}
mod p68 { use super::*; macro_rules! m { ($a:tt) => { $a < 3 } }
    pub fn run() { out(m!(1) as i32); }
}
mod p69 { use super::*; macro_rules! m { ($a:expr) => { $a } }
    pub fn run() { out((m!(1 < 2) == true) as i32); }
}
mod p70 { use super::*; macro_rules! m { ($a:expr) => { $a[0] } }
    pub fn run() { out(m!([1, 2])); let x = [3]; out(m!(x)); out(m!({ x })); }
}
mod p72 { use super::*; macro_rules! m { ($a:expr) => { *$a } }
    pub fn run() { let x = &3; out(m!(x) + m!({ x })); }
}
mod p73 { use super::*; macro_rules! m { ($a:literal) => { $a.me() } }
    pub fn run() { out(m!(3)); out(m!(-3)); out(-m!(-3)); }
}
mod p74 { use super::*; macro_rules! m { ($a:literal) => { -$a } }
    pub fn run() { out(m!(3)); out(m!(-3)); }
}
mod p75 { use super::*; macro_rules! m { ($a:literal) => { match 5 { $a => 1, _ => 0 } } }
    pub fn run() { out(m!(3)); out(m!(-3)); out(m!(5)); }
}
mod p76 { use super::*; macro_rules! m { ($a:expr) => { match 5 { $a => 1, _ => 0 } } }
    pub fn run() { out(m!(3)); out(m!(-3)); out(m!(5)); }
}
mod p77 { use super::*; macro_rules! m { ($a:literal, $b:literal) => { match 5 { $a..=$b => 1, _ => 0 } } }
    pub fn run() { out(m!(3, 9)); out(m!(-3, 4)); }
}
fn main() {
    p0::run(); ch(10);
    p2::run(); ch(10);
    p3::run(); ch(10);
    p5::run(); ch(10);
    p6::run(); ch(10);
    p7::run(); ch(10);
    p8::run(); ch(10);
    p10::run(); ch(10);
    p11::run(); ch(10);
    p12::run(); ch(10);
    p13::run(); ch(10);
    p18::run(); ch(10);
    p20::run(); ch(10);
    p21::run(); ch(10);
    p22::run(); ch(10);
    p24::run(); ch(10);
    p26::run(); ch(10);
    p28::run(); ch(10);
    p29::run(); ch(10);
    p30::run(); ch(10);
    p31::run(); ch(10);
    p32::run(); ch(10);
    p33::run(); ch(10);
    p34::run(); ch(10);
    p35::run(); ch(10);
    p36::run(); ch(10);
    p37::run(); ch(10);
    p38::run(); ch(10);
    p39::run(); ch(10);
    p41::run(); ch(10);
    p42::run(); ch(10);
    p43::run(); ch(10);
    p45::run(); ch(10);
    p46::run(); ch(10);
    p55::run(); ch(10);
    p56::run(); ch(10);
    p57::run(); ch(10);
    p58::run(); ch(10);
    p59::run(); ch(10);
    p60::run(); ch(10);
    p61::run(); ch(10);
    p64::run(); ch(10);
    p65::run(); ch(10);
    p66::run(); ch(10);
    p68::run(); ch(10);
    p69::run(); ch(10);
    p70::run(); ch(10);
    p72::run(); ch(10);
    p73::run(); ch(10);
    p74::run(); ch(10);
    p75::run(); ch(10);
    p76::run(); ch(10);
    p77::run(); ch(10);
}
