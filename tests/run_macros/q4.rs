extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } }
trait Me { fn me(self) -> i32; } impl Me for i32 { fn me(self) -> i32 { self + 1 } }
mod p0 { use super::*; 
    pub fn run() { core::assert!(true); std::assert_eq!(1, 1); ::std::assert!(true); ::core::assert_ne!(1, 2); out(1); }
}
mod p4 { use super::*; macro_rules! t { ($a:ty) => { [$a; 2] }; ($a:ty, $b:ty) => { ($a, $b) } }
    pub fn run() { let x: t!(u8) = [1, 2]; let y: t!(t!(i32), &i32) = ([1, 2], &3); out(y.0[1] + *y.1 + x[0] as i32); }
}
mod p5 { use super::*; struct G<T>(T); macro_rules! t { ($a:ty) => { G<$a> } } impl t!(i32) { fn f(&self) -> i32 { self.0 } } fn h(x: t!(u8)) -> t!(i32) { G(x.0 as i32) }
    pub fn run() { out(G(3).f()); out(h(G(4)).0); let x: G<t!(u8)> = G(G(1)); out(x.0.0 as i32); }
}
mod p6 { use super::*; struct G<T>(T); trait Q { type A; fn q(&self) -> i32; } macro_rules! t { ($a:ty) => { G<$a> } } impl Q for t!(i32) { type A = t!(u8); fn q(&self) -> i32 { 5 } } fn z<X: Q>(x: X) -> i32 { x.q() }
    pub fn run() { out(z(G(1i32))); }
}
mod p7 { use super::*; macro_rules! p { () => { 1 | 2 }; ($a:ident) => { ($a, _) }; ($a:pat, $b:pat) => { ($a, $b) } }
    pub fn run() { match 2 { p!() => out(1), _ => out(2) } let p!(x) = (3, 4); out(x); let p!(y, z) = (5, 6); out(y + z); if let p!(1, w) = (1, 7) { out(w); } match (1, 2) { p!(p!(), p!()) => out(8), _ => out(9) } }
}
mod p8 { use super::*; macro_rules! p { () => { 1 | 2 } }
    pub fn run() { match 2 { p!() | 3 => out(1), _ => out(2) } match (3, 4) { (p!() | 3, 4) => out(1), _ => out(2) } let c = |(a, _): (i32, i32)| a; out(c((1, 2))); }
}
mod p9 { use super::*; macro_rules! p { () => { 1 | 2 } }
    pub fn run() { match 2 { p!() if false => out(1), p!() if true => out(3), _ => out(2) } }
}
mod p10 { use super::*; macro_rules! p { ($e:expr) => { 0..=$e } }
    pub fn run() { match 2 { p!(3) => out(1), _ => out(2) } }
}
mod p11 { use super::*; enum E { A(i32), B { x: i32 }, C } macro_rules! p { ($v:ident, $x:ident) => { E::$v { $x } }; ($v:ident($x:ident)) => { E::$v($x) }; ($v:ident) => { E::$v } }
    pub fn run() { for e in 0..3 { let v = if e == 0 { E::A(1) } else if e == 1 { E::B { x: 2 } } else { E::C }; match v { p!(A(q)) => out(q), p!(B, x) => out(x), p!(C) => out(9) } } }
}
mod p12 { use super::*; macro_rules! p { ($p:pat) => { |$p: (i32, i32)| 1 } }
    pub fn run() { out(p!((a, b))((1, 2))); }
}
mod p13 { use super::*; macro_rules! p { ($p:pat, $e:expr) => { |$p: (i32, i32)| $e } }
    pub fn run() { out(p!((a, b), a + b)((1, 2))); }
}
mod p14 { use super::*; macro_rules! f { ($p:pat) => { fn g($p: (i32, i32)) -> i32 { 1 } } } f!((a, b));
    pub fn run() { out(g((1, 2))); }
}
mod p15 { use super::*; macro_rules! f { ($p:pat, $b:block) => { fn g($p: (i32, i32)) -> i32 $b } } f!((a, b), { a * b });
    pub fn run() { out(g((4, 2))); }
}
mod p17 { use super::*; struct S { a: i32, b: i32 } macro_rules! s { ($($f:ident $(: $e:expr)?),*) => { S { $($f $(: $e)?),* } } }
    pub fn run() { let a = 3; let s = s!(a, b: 4); out(s.a + s.b); let s!(a, b) = s; out(a * b); }
}
mod p18 { use super::*; struct S { a: i32, b: i32 } macro_rules! s { ($($f:tt)*) => { S { $($f)* } } }
    pub fn run() { let t = s!(a: 1, b: 2); let s = s!(a: 5, ..t); out(s.a + s.b); let s!(a: q, ..) = s; out(q); }
}
mod p19 { use super::*; struct S { x: i32 } macro_rules! s { ($s:expr) => { { let x = 5; $s.x + x } } }
    pub fn run() { let s = S { x: 1 }; out(s!(s)); out(s!(S { x: 7 })); let x = 9; out(s!(S { x })); }
}
mod p20 { use super::*; macro_rules! s { ($n:ident) => { struct $n { x: i32 } impl $n { fn new(x: i32) -> Self { Self { x } } fn x(&self) -> i32 { let Self { x } = self; *x } } } } s!(Q);
    pub fn run() { out(Q::new(4).x()); out(Q { x: 5 }.x()); }
}
mod p21 { use super::*; macro_rules! w { ($i:ident in $e:expr => $b:block) => { { let mut $i = 0; while $i < $e { $b $i += 1; } } } }
    pub fn run() { w!(i in 3 => { out(i); if i == 1 { i += 1; continue; } }); }
}
mod p22 { use super::*; macro_rules! l { ($l:lifetime $b:block) => { $l: loop { loop $b break; } } }
    pub fn run() { l!('a { out(1); break 'a; }); let mut i = 0; l!('b { i += 1; if i < 3 { continue 'b; } break; }); out(i); }
}
mod p23 { use super::*; macro_rules! l { ($e:expr) => { 'a: loop { let _ = $e; break 'a; } } }
    pub fn run() { 'a: loop { l!(break 'a); }  out(2); }
}
mod p24 { use super::*; macro_rules! l { ($e:expr) => { 'a: loop { let _x = $e; out(7); break 'a; } } }
    pub fn run() { 'a: loop { l!({ if true { break 'a; } 3 }); out(8); }  out(2); }
}
mod p25 { use super::*; macro_rules! g { ($n:ident $l:lifetime $t:ty) => { fn $n<$l>(x: &$l $t) -> &$l $t { x } } } g!(f 'a i32);
    pub fn run() { out(*f(&3)); }
}
mod p26 { use super::*; macro_rules! g { ($($n:ident: $($b:ident)+),*) => { fn f<$($n: $($b +)+ Sized),*>($(_: $n),*) -> i32 { 3 } } } g!(A: Copy Clone, B: Me);
    pub fn run() { out(f(1u8, 2)); }
}
mod p27 { use super::*; macro_rules! c { ($($k:ident)|+) => { 0 $(+ $k)+ } }
    pub fn run() { let (a, b) = (1, 2); out(c!(a | b));  }
}
mod p28 { use super::*; macro_rules! c { ($($k:ident)+ $(,)?) => { 0 $(+ $k)+ }; ($($k:ident),+) => { 0 $(* $k)+ } }
    pub fn run() { let (a, b) = (1, 2); out(c!(a b,)); out(c!(a, b)); }
}
mod p29 { use super::*; macro_rules! c { ($($a:ident: [$($b:expr),*]);* $(;)?) => { $( let $a = 0 $(+ $b)*; )* } }
    pub fn run() { c!(x: [1, 2, 3]; y: []; z: [4];); out(x); out(y); out(z); }
}
mod p30 { use super::*; macro_rules! c { ($($a:ident [$($b:ident)*])*) => { $( $( out($a * $b); )* )* } }
    pub fn run() { let (a, b, c) = (1, 2, 3); c!(a [b c] b [] c [a b]); }
}
mod p31 { use super::*; macro_rules! c { ($a:ident [$($b:ident)*]) => { $( out($a * $b); )* } }
    pub fn run() { let (a, b, c) = (1, 2, 3); c!(a [b c]); }
}
mod p32 { use super::*; macro_rules! c { ($($a:ident)*, $($b:ident)*) => { $( out($a * $b); )* } }
    pub fn run() { let (a, b, c) = (1, 2, 3); c!(a b, b c); }
}
mod p33 { use super::*; macro_rules! rev { ([] $($r:tt)*) => { [$($r),*] }; ([$h:tt $($t:tt)*] $($r:tt)*) => { rev!([$($t)*] $h $($r)*) } }
    pub fn run() { let r = rev!([1 2 3 4]); for i in 0..4 { out(r[i]); } }
}
mod p34 { use super::*; macro_rules! cb { ($m:ident $($a:tt)*) => { $m!(x $($a)*) } } macro_rules! k { (x $a:expr) => { $a * 2 } }
    pub fn run() { out(cb!(k 3 + 4)); }
}
mod p35 { use super::*; macro_rules! cb { ($m:ident ! $($a:tt)*) => { $m ! ( $($a)* ) } } macro_rules! k { ($a:expr) => { $a * 2 } }
    pub fn run() { out(cb!(k ! 3 + 4)); out(k ! (4)); out(k ! [4]); }
}
mod p36 { use super::*; macro_rules! cb { ($m:path, $a:expr) => { $m!($a) } }
    pub fn run() { out(1); }
}
mod p37 { use super::*; macro_rules! o { ($a:expr, $($o:tt)+) => { $a $($o)+ } }
    pub fn run() { out(o!(3, + 4 * 2)); out(o!(3, .me())); let mut x = 1; o!(x, = 5); out(x); o!(x, += 5); out(x); out(o!(1 + 1, * 2));  }
}
mod p38 { use super::*; macro_rules! neg { ($a:expr) => { -$a } }
    pub fn run() { out(neg!(3 + 4)); out(neg!(-3)); out(3 - neg!(1)); out(2 * neg!(1 + 1)); out(neg!(1).me()); }
}
mod p40 { use super::*; macro_rules! rf { ($a:expr) => { &mut $a } }
    pub fn run() { let mut x = [1, 2]; *rf!(x[0]) = 5; rf!(x)[1] = 6; out(x[0] + x[1]); let r = rf!(3 + 4); *r += 1; out(*r); }
}
fn main() {
    p0::run(); ch(10);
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
    p17::run(); ch(10);
    p18::run(); ch(10);
    p19::run(); ch(10);
    p20::run(); ch(10);
    p21::run(); ch(10);
    p22::run(); ch(10);
    p23::run(); ch(10);
    p24::run(); ch(10);
    p25::run(); ch(10);
    p26::run(); ch(10);
    p27::run(); ch(10);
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
    p40::run(); ch(10);
}
