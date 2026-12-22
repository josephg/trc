// Macros in the types of items, of which later ones may use macros defined in between, or defined again.
extern "C" { fn putchar(c: i32) -> i32; }
macro_rules! aa { () => { u16 }; }
pub struct S { pub a: aa!(), b: (aa!(), u8) }
fn f(a: aa!()) -> aa!() { a }
type Ta = [aa!(); 2];
macro_rules! bb { ($t:ty) => { ($t, u8) }; }
pub struct T { pub a: bb!(aa!()), b: bb!(u64) }
fn g(a: bb!(u8)) -> aa!() { a.0 as u16 }
macro_rules! aa { () => { u64 }; }
struct U { a: aa!() }
enum E { A(aa!()), B { b: bb!(aa!()) } }
fn h(a: aa!()) -> aa!() { a }
impl U { const K: aa!() = 1 << 40; fn m(&self, b: aa!()) -> bb!(aa!()) { (self.a + b, 1) } }
type Tb = [aa!(); 2];
mod m {
    macro_rules! aa { () => { u8 }; }
    pub struct V(pub aa!());
    pub fn f(a: aa!()) -> aa!() { a }
}
struct W { a: aa!() }
fn main() {
    let l = [std::mem::size_of::<S>(), std::mem::size_of::<T>(), std::mem::size_of::<U>(), std::mem::size_of::<E>(), std::mem::size_of::<Ta>(), std::mem::size_of::<Tb>(), std::mem::size_of::<m::V>(), std::mem::size_of::<W>()];
    for x in l { unsafe { putchar(48 + x as i32); } }
    let s = S { a: f(1u16), b: (g((1, 2)), 3) };
    let u = U { a: h(U::K) };
    let (k, _) = u.m(s.a as u64 + s.b.0 as u64);
    assert!(k == (1 << 40) + 2 && m::f(1) == m::V(1).0);
    let t = T { a: (5, 1), b: (1 << 33, 1) };
    assert!(t.a.0 == 5u16 && t.b.0 >> 33 == 1u64);
    if let (E::A(x), E::B { b }) = (E::A(9), E::B { b: (8, 1) }) { assert!(x + b.0 == 17); }
}
