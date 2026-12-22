//@ a.rs
pub trait Shape { const SIDES: u32; type Unit; fn area(&self) -> i64; fn unit(&self) -> Self::Unit; fn name(&self) -> &'static str { "shape" } fn double(&self) -> i64 { self.area() * 2 } }
pub trait Named { fn id(&self) -> i64; }
impl<T: Shape> Named for T { fn id(&self) -> i64 { T::SIDES as i64 * 1000 + self.area() } }
pub struct Sq(pub i64);
impl Shape for Sq { const SIDES: u32 = 4; type Unit = u8; fn area(&self) -> i64 { self.0 * self.0 } fn unit(&self) -> u8 { 7 } }
pub fn total<S: Shape>(l: &[S]) -> i64 { let mut s = 0; let mut i = 0; while i < l.len() { s += l[i].area(); i += 1; } s }
pub trait Conv<T> { fn conv(self) -> T; }
impl Conv<i64> for u8 { fn conv(self) -> i64 { self as i64 } }
pub fn conv<A: Conv<B>, B>(a: A) -> B { a.conv() }
pub struct Pair<A, B> { pub a: A, pub b: B }
impl<A: Copy, B: Copy> Pair<A, B> { pub fn new(a: A, b: B) -> Self { Pair { a, b } } pub fn swap(&self) -> Pair<B, A> { Pair { a: self.b, b: self.a } } pub const K: i64 = 12; }
impl Pair<i64, i64> { pub fn sum(&self) -> i64 { self.a + self.b } }
//@ b.rs: a
use a::*;
pub struct Rect { pub w: i64, pub h: i64 }
impl Shape for Rect { const SIDES: u32 = 4; type Unit = i64; fn area(&self) -> i64 { self.w * self.h } fn unit(&self) -> i64 { self.w } fn name(&self) -> &'static str { "rect" } }
impl Conv<Rect> for i64 { fn conv(self) -> Rect { Rect { w: self, h: 1 } } }
pub trait Ext { fn quad(&self) -> i64; }
impl<T: Named> Ext for T { fn quad(&self) -> i64 { self.id() * 4 } }
impl<T> Conv<Wrap<T>> for Wrap<Wrap<T>> { fn conv(self) -> Wrap<T> { self.0 } }
pub struct Wrap<T>(pub T);
//@ main.rs: a b io
use a::{conv, total, Conv, Named, Pair, Shape, Sq};
use b::{Ext, Rect, Wrap};
struct Tri;
impl Shape for Tri { const SIDES: u32 = 3; type Unit = (); fn area(&self) -> i64 { 6 } fn unit(&self) {} }
impl Conv<Tri> for Sq { fn conv(self) -> Tri { Tri } }
impl Conv<Sq> for Tri { fn conv(self) -> Sq { Sq(9) } }
fn show<S: Shape>(s: &S) where S::Unit: Sized { io::s(s.name()); io::s(" "); io::n(s.id()); io::n(s.double()); io::n(s.quad()); }
fn main() {
    show(&Sq(3)); show(&Rect { w: 2, h: 5 }); show(&Tri); Tri.unit();
    io::n(total(&[Sq(1), Sq(2)])); io::n(Sq(1).unit() as i64); io::n(Rect { w: 8, h: 1 }.unit());
    io::n(conv::<u8, i64>(200)); let r: Rect = conv(5i64); io::n(r.w);
    let s: Sq = Tri.conv(); io::n(s.0); let t: Tri = s.conv(); io::n(t.area());
    let p = Pair::new(1i64, 2i64); io::n(p.swap().a); io::n(p.sum()); io::n(Pair::<u8, char>::K);
    let w: Wrap<i64> = Wrap(Wrap(5)).conv(); io::n(w.0);
}
//@ expected
shape 4009
18
16036
rect 4010
20
16040
shape 3006
12
12024
5
7
8
200
5
9
6
2
3
12
5
