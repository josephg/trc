#![feature(specialization)]
#![allow(incomplete_features)]
// Specialization together with trait objects: vtables of specialized impls, `default` fns in them, impls of all types beside those for an object.
trait Tr { fn a(&self) -> u32; fn b(&self) -> u32 { 1000 } fn c(&self) -> u32; }
impl<T> Tr for T { default fn a(&self) -> u32 { 1 } default fn b(&self) -> u32 { 2 } fn c(&self) -> u32 { self.a() * 10 + self.b() } }
impl<T: Copy> Tr for T { default fn a(&self) -> u32 { 3 } }
impl Tr for u8 { fn a(&self) -> u32 { *self as u32 } }
struct N;
fn three(x: &dyn Tr) -> (u32, u32, u32) { (x.a(), x.b(), x.c()) }
fn all<T>(x: &T) -> (u32, u32, u32) { three(x) }

trait Name { fn name(&self) -> u32; }
trait X { fn x(&self) -> u32; }
impl<T: ?Sized> Name for T { default fn name(&self) -> u32 { 1 } }
impl Name for dyn X { fn name(&self) -> u32 { 100 + self.x() } }
impl<'a> Name for dyn X + Send + 'a { fn name(&self) -> u32 { 200 + self.x() } }
impl Name for str { fn name(&self) -> u32 { self.len() as u32 } }
impl<T> Name for [T] { default fn name(&self) -> u32 { 50 } }
impl Name for [u8] { fn name(&self) -> u32 { 60 } }
impl X for u8 { fn x(&self) -> u32 { *self as u32 } }
fn name<T: ?Sized>(x: &T) -> u32 { x.name() }

// The other way round: of the impl for all types, the object is one, and it is asked by itself.
trait Fall { fn f(&self) -> u32; }
impl<T: ?Sized + X> Fall for T { default fn f(&self) -> u32 { self.x() + 1 } }
impl Fall for u8 { fn f(&self) -> u32 { 99 } }
fn fall<T: ?Sized + Fall>(x: &T) -> u32 { x.f() }

// Associated types and supertraits in a vtable.
trait Mk { type O: X + Default; fn mk(&self) -> u32; }
impl<T> Mk for T { default type O = u8; default fn mk(&self) -> u32 { 7 } }
#[derive(Default)] struct W; impl X for W { fn x(&self) -> u32 { 42 } }
impl Mk for N { type O = W; fn mk(&self) -> u32 { <N as Mk>::O::default().x() } }
trait Sub: Tr + Name { fn s(&self) -> u32 { self.a() + self.name() } }
impl<T> Sub for T {}
struct D<'a>(&'a mut u32);
trait End { fn end(&mut self) -> u32; }
impl<T> End for T { default fn end(&mut self) -> u32 { 0 } }
impl End for D<'_> { fn end(&mut self) -> u32 { *self.0 += 1; *self.0 } }

fn main() {
    assert_eq!((three(&N), three(&5i32), three(&9u8)), ((1, 2, 12), (3, 2, 32), (9, 2, 92)));
    assert_eq!((all(&N), all(&5i32), all(&9u8), all(&&N)), ((1, 2, 12), (3, 2, 32), (9, 2, 92), (3, 2, 32)));
    let x: &dyn X = &5u8; let y: &(dyn X + Send) = &6u8;
    assert_eq!((x.name(), name(x), y.name(), name(y), name(&x), name(&5u8)), (105, 105, 206, 206, 1, 1));
    assert_eq!((name("abc"), name(&[1u8, 2][..]), name(&[1u16][..]), name(&[1u8])), (3, 60, 50, 1));
    assert_eq!((fall(x), fall(&5u8), x.f(), 5u8.f()), (6, 99, 6, 99));
    let l: [&dyn Name; 3] = [&N, &x, &"ab"]; let mut n = 0; for i in l { n += i.name(); } assert_eq!(n, 3);
    let m: [&dyn Mk<O = W>; 1] = [&N]; assert_eq!(m[0].mk(), 42);
    let s: &dyn Sub = &4u8; let t: &dyn Tr = s; assert_eq!((s.s(), t.a(), s.c()), (5, 4, 42));
    let mut c = 7; { let mut d = D(&mut c); let e: &mut dyn End = &mut d; e.end(); assert_eq!(e.end(), 9); } assert_eq!(c, 9);
    let mut z = 1u8; let e: &mut dyn End = &mut z; assert_eq!(e.end(), 0);
}
