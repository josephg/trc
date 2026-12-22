// `impl Trait` in results.
trait Shape { fn area(&self) -> i32; fn twice(&self) -> i32 { self.area() * 2 } }
struct Sq(i32);
struct Re { w: i32, h: i32, name: [u8; 9] }
impl Shape for Sq { fn area(&self) -> i32 { self.0 * self.0 } }
impl Shape for Re { fn area(&self) -> i32 { self.w * self.h + self.name[8] as i32 } fn twice(&self) -> i32 { 7 } }
// The inherent method is not visible outside.
impl Sq { fn twice(&self) -> i32 { -1 } }
fn sq(n: i32) -> impl Shape { let s = Sq(n); assert!(s.twice() == -1); s }
fn re(w: i32, h: i32) -> impl Shape { Re { w, h, name: *b"rectangle" } }
fn adder(n: i32) -> impl Fn(i32) -> i32 { move |x| x + n }
fn plain() -> impl Fn(u8) -> u8 { |x| x + 1 }
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn counter() -> impl FnMut() -> u32 { let mut n = 0; move || { n += 1; n } }
fn count(n: u32) -> impl Iterator<Item = u32> { (0..n).map(|x| x * x) }
struct Down(u8);
impl Iterator for Down { type Item = u8; fn next(&mut self) -> Option<u8> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } }
fn down(n: u8) -> impl Iterator<Item = u8> { Down(n) }
fn number() -> impl Copy + Into<i64> { 7i32 }
fn wide() -> impl Copy + Into<i64> { 1i64 << 40 }
fn text() -> impl Name + Copy { "text" }
trait Name { fn name(&self) -> &str; } impl Name for &str { fn name(&self) -> &str { self } }
fn pair() -> (impl Shape, impl Fn(i32) -> i32) { (Sq(4), |x| x * 10) }
fn maybe(b: bool) -> Option<impl Shape> { if b { Some(Sq(5)) } else { None } }
fn early(n: i32) -> Result<impl Shape, i32> { if n < 0 { return Err(n); } Ok(Re { w: n, h: 1, name: [0; 9] }) }
fn unit() -> impl Sized {}
fn id<T: Shape>(t: T) -> impl Shape { t }
fn both<T: Copy>(t: T) -> impl Fn() -> (T, T) { move || (t, t) }
fn never(b: bool) -> impl Fn() -> i32 { if b { return || 5; } panic!() }
fn sum(n: u32) -> impl Into<u64> + Copy { if n == 0 { return 0u32; } let x: u64 = sum(n - 1).into(); n + x as u32 }
fn nested(n: i32) -> impl Fn(i32) -> i32 { let f = adder(n); let g = adder(n * 10); move |x| f(g(x)) }
fn refer<'a>(v: &'a [i32]) -> impl Fn(usize) -> &'a i32 + 'a { move |i| &v[i] }
fn total(s: &impl Shape) -> i32 { s.area() + s.twice() }
struct W { k: i32 }
impl W {
    fn mul(&self) -> impl Fn(i32) -> i32 + '_ { move |x| x * self.k }
    fn make(k: i32) -> impl Shape { Sq(k) }
}
struct Bx<T>(T);
impl<T: Shape + Copy> Bx<T> { fn get(&self) -> impl Shape { self.0 } }
impl Clone for Sq { fn clone(&self) -> Sq { Sq(self.0) } }
impl Copy for Sq {}
static mut LOG: u32 = 0;
struct D(u32);
impl Drop for D { fn drop(&mut self) { unsafe { LOG = LOG * 10 + self.0; } } }
impl Shape for D { fn area(&self) -> i32 { self.0 as i32 } }
fn droppy(n: u32) -> impl Shape { D(n) }
fn holds(n: u32) -> impl Fn() -> i32 { let d = droppy(n); move || d.area() }
mod m { pub fn hidden() -> impl Fn() -> i32 { struct S(i32); let s = S(9); move || s.0 } }

fn main() {
    let (a, b) = (sq(3), re(2, 5));
    assert!(a.area() == 9 && a.twice() == 18);
    assert!(b.area() == 10 + 101 && b.twice() == 7);
    assert!(total(&a) == 27 && total(&id(sq(2))) == 12 && total(&id(id(re(1, 1)))) == 109);
    assert!(adder(5)(6) == 11 && plain()(1) == 2);
    let f = compose(adder(1), |x| x as i64 * 100);
    assert!(f(1) == 200);
    let g = compose(f, compose(|x: i64| x + 1, |x| [x, x]));
    assert!(g(2) == [301, 301]);
    let mut c = counter();
    assert!(c() == 1 && c() == 2 && { let mut d = counter(); d() } == 1 && c() == 3);
    let mut s = 0;
    for x in count(5) { s += x; }
    assert!(s == 30);
    let mut d = down(3);
    assert!(d.next() == Some(2) && d.next() == Some(1) && d.next() == Some(0) && d.next().is_none());
    let n = number();
    let (x, y): (i64, i64) = (n.into(), n.into());
    assert!(x + y == 14 && Into::<i64>::into(wide()) == 1 << 40);
    let t = text();
    assert!(t.name().len() == 4 && t.name() == "text");
    let (p, q) = pair();
    assert!(p.area() == 16 && q(3) == 30);
    assert!(maybe(true).unwrap().area() == 25 && maybe(false).is_none());
    assert!(match early(3) { Ok(s) => s.area() == 3, Err(_) => false } && match early(-3) { Ok(_) => false, Err(e) => e == -3 });
    let _u = unit();
    assert!(both(3)() == (3, 3) && both("ab")().1 == "ab" && both((1u8, 2u64))().0 .1 == 2);
    assert!(never(true)() == 5);
    let z: u64 = sum(10).into();
    assert!(z == 55);
    assert!(nested(1)(100) == 111);
    let v = [1, 2, 3];
    assert!(*refer(&v)(2) == 3);
    let w = W { k: 6 };
    assert!(w.mul()(7) == 42 && W::make(2).area() == 4 && Bx(Sq(6)).get().area() == 36);
    {
        let _a = droppy(1);
        let h = holds(2);
        assert!(h() == 2);
        droppy(3);
        let k = [droppy(4), droppy(5)];
        assert!(k[1].area() == 5);
    }
    assert!(unsafe { LOG } == 34521);
    assert!(m::hidden()() == 9);
    let mut l = [sq(1), sq(2)];
    l[0] = sq(7);
    l.swap(0, 1);
    assert!(l[1].area() == 49);
    assert!(named(&3, 4u8).0 == 4 && Keep([1, 2]).give() == [1, 2]);
}
// Which parameters the hidden type may name.
fn named<'a, T: Copy>(_: &'a i32, t: T) -> (T, impl Sized + use<'a, T>) { (t, [t; 2]) }
struct Keep<const N: usize>([u8; N]);
impl<const N: usize> Keep<N> { fn give(&self) -> impl PartialEq<[u8; N]> + use<N,> { self.0 } }
