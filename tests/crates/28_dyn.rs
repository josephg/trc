//@ a.rs
pub trait Shape { fn area(&self) -> i64; fn name(&self) -> &'static str { "shape" } fn hid(&self) -> i64 where Self: Sized { 99 } }
pub trait Solid: Shape + Tag { type Of; fn volume(&self, h: i64) -> i64 { self.area() * h } fn of(&self) -> Self::Of; }
pub trait Tag { fn tag(&self) -> i64 { 40 } }
pub struct Sq(pub i64);
impl Shape for Sq { fn area(&self) -> i64 { self.0 * self.0 } }
impl Tag for Sq {}
impl Solid for Sq { type Of = u8; fn of(&self) -> u8 { 3 } }
pub fn sum(l: &[&dyn Shape]) -> i64 { let mut n = 0; for x in l { n += x.area(); } n }
pub fn gen<'a, T: Shape>(t: &'a T) -> &'a (dyn Shape + 'a) { t }
pub fn hidden(k: i64) -> impl Shape { struct H(i64); impl Shape for H { fn area(&self) -> i64 { self.0 } fn name(&self) -> &'static str { "hidden" } } H(k) }
pub fn adder(k: i64) -> impl Fn(i64) -> i64 { move |x| x + k }
pub fn call(f: &dyn Fn(i64) -> i64) -> i64 { f(5) }
pub fn each<F: ?Sized + FnMut(i64)>(f: &mut F) { f(1); f(2) }
pub static ALL: [&(dyn Shape + Sync); 2] = [&Sq(2), &Sq(3)];
impl dyn Shape { pub fn twice(&self) -> i64 { self.area() * 2 } }
//@ b.rs: a
use a::{Shape, Solid, Tag};
pub struct Rect { pub w: i64, pub h: i64 }
impl Shape for Rect { fn area(&self) -> i64 { self.w * self.h } fn name(&self) -> &'static str { "rect" } }
impl Tag for Rect { fn tag(&self) -> i64 { 41 } }
impl Solid for Rect { type Of = u8; fn of(&self) -> u8 { 8 } }
pub fn up(s: &dyn Solid<Of = u8>) -> &dyn Tag { s }
pub fn show<'a>() -> &'a dyn Solid<Of = u8> { &Rect { w: 2, h: 7 } }
//@ main.rs: a b io
use a::{Shape, Solid, Tag};
struct Tri;
impl Shape for Tri { fn area(&self) -> i64 { 6 } }
fn main() {
    let (s, r) = (a::Sq(4), b::Rect { w: 3, h: 5 });
    io::n(a::sum(&[&s, &r, &Tri])); io::n(a::gen(&r).area()); io::s(a::gen(&r).name()); io::n(a::gen(&Tri).twice());
    let h = a::hidden(12); let d: &dyn Shape = &h; io::s(d.name()); io::n(d.area());
    let k = a::adder(7); io::n(a::call(&k)); io::n(a::call(&|x| x * 2));
    let mut n = 0; a::each(&mut |x| n += x); { let f: &mut dyn FnMut(i64) = &mut |x| n += x; a::each(f); } io::n(n);
    for x in a::ALL { io::n(x.area()); }
    let v: &dyn Solid<Of = u8> = &s; io::n(v.volume(10)); io::n(v.of() as i64); io::n(b::up(v).tag()); io::n(b::up(&r).tag()); let t: &dyn Shape = b::show(); io::n(t.area());
}
//@ expected
37
15
rect12
hidden12
12
10
6
4
9
160
3
40
41
14
