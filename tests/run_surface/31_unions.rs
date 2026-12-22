// Unions.
use core::mem::{align_of, size_of, ManuallyDrop, needs_drop};
#[derive(Clone, Copy)] union Bits { i: u32, f: [u8; 4], h: (u16, u16) }
#[repr(C)] #[derive(Clone, Copy)] union Wide { a: u64, b: [u32; 3], c: u8 }
#[repr(C, packed(2))] union Tight { a: u64, b: u8 }
#[repr(align(16))] union Big { a: u8 }
#[repr(C)] struct Tagged { tag: u8, v: Wide }
union Gen<T: Copy, const N: usize> { one: T, all: [T; N], raw: [u8; 4] }
impl<T: Copy, const N: usize> Gen<T, N> { const fn new(t: T) -> Self { Gen { one: t } } fn get(&self) -> T { unsafe { self.one } } fn set(&mut self, i: usize, t: T) { unsafe { self.all[i] = t; } } }
union Refs<'a, T> { r: &'a T, m: ManuallyDrop<T>, p: *const T, t: (&'a u8, ManuallyDrop<T>), n: () }
static mut DROPS: u32 = 0;
struct D(u32); impl Drop for D { fn drop(&mut self) { unsafe { DROPS += self.0; } } }
fn drops() -> u32 { unsafe { DROPS } }
union Own { d: ManuallyDrop<D>, n: u32 }
impl Drop for Own { fn drop(&mut self) { unsafe { DROPS += 100; ManuallyDrop::drop(&mut self.d); } } }
trait Low { fn low(&self) -> u8; }
impl Low for Bits { fn low(&self) -> u8 { unsafe { self.f[0] } } }
const K: Bits = Bits { i: 0x01020304 };
const KB: [u8; 4] = unsafe { K.f };
static ST: Gen<u32, 2> = Gen::new(77);
static mut SM: Bits = Bits { i: 5 };
mod inner { pub union P { pub x: u8, y: u8 } pub fn mk() -> P { P { y: 9 } } }
fn union(union: u32) -> u32 { union + 1 }
macro_rules! mk { ($n:ident { $($f:ident: $t:ty),* }) => { #[allow(dead_code)] #[derive(Copy, Clone)] pub union $n { $($f: $t),* } }; }
macro_rules! item { ($i:item) => { $i }; }
mk! { Made { a: u8, b: i8 } }
item! { union Item { a: u8, b: bool } }
fn pick(b: Bits) -> u32 { unsafe { match b { Bits { i: 5 } => 1, Bits { h: (7, x) } => x as u32, Bits { f: _ } => 3 } } }
fn main() {
    unsafe {
        let mut b = Bits { i: 0x04030201 };
        assert!(b.f == [1, 2, 3, 4] && b.h.0 == 0x0201 && b.low() == 1);
        b.f[1] = 9; b.h.1 = 0; assert!(b.i == 0x0901);
        b.i += 1; let c = b; b.i = 0; assert!(c.i == 0x0902 && b.i == 0);
        let r = &mut b.f; r[3] = 1; assert!(b.i == 1 << 24);
        let Bits { i } = b; let Bits { h: (_, ref mut hi) } = b; *hi = 2; assert!(i == 1 << 24 && b.i == 2 << 16);
    }
    // Writing is safe, and so is the address of a field.
    let mut w = Wide { c: 1 }; w.b = [1, 2, 3]; unsafe { w.b[1] = 7; } w.a = 1 << 40; let p = &raw const w.a; assert!(unsafe { *p == 1 << 40 && w.b[0] == 0 && w.b[1] == 256 && w.b[2] == 3 });
    let mut t = Tagged { tag: 1, v: w }; unsafe { t.v.b[2] = 4; } assert!(t.tag == 1 && unsafe { t.v.b[2] } == 4);
    assert!(size_of::<Bits>() == 4 && size_of::<Wide>() == 16 && size_of::<Tight>() == 8 && align_of::<Tight>() == 2 && size_of::<Big>() == 16 && size_of::<Tagged>() == 24 && size_of::<Gen<u16, 3>>() == 6);
    let _ = Tight { b: 1 }; let _ = Big { a: 1 };
    let mut g = Gen::<u16, 4> { one: 1 }; g.set(0, 5); g.set(3, 6); assert!(g.get() == 5 && unsafe { g.all[3] } == 6 && size_of::<Gen<u16, 4>>() == 8 && ST.get() == 77);
    let x = 8u8; let mut f = Refs { r: &x }; assert!(unsafe { *f.r } == 8); f.p = &x; assert!(unsafe { *f.p } == 8); f.m = ManuallyDrop::new(3); assert!(unsafe { *f.m } == 3); f.t = (&x, ManuallyDrop::new(4)); assert!(unsafe { *f.t.0 + *f.t.1 } == 12); f.n = ();
    assert!(!needs_drop::<Refs<D>>() && needs_drop::<Own>());
    { let _r: Refs<D> = Refs { m: ManuallyDrop::new(D(1)) }; } assert!(drops() == 0);
    { let mut o = Own { n: 0 }; o.d = ManuallyDrop::new(D(5)); } assert!(drops() == 105);
    { let mut o = Own { d: ManuallyDrop::new(D(1)) }; o = Own { d: ManuallyDrop::new(D(2)) }; let _q = o; } assert!(drops() == 308);
    assert!(KB == [4, 3, 2, 1] && unsafe { SM.i = 6; SM.f[0] } == 6);
    assert!(unsafe { inner::mk().x } == 9 && union(1) == 2 && unsafe { Made { a: 255 }.b == -1 && Item { a: 1 }.b });
    unsafe { assert!(pick(Bits { i: 5 }) == 1 && pick(Bits { h: (7, 8) }) == 8 && pick(Bits { i: 1 }) == 3); }
    // In a closure, and in a fn.
    let mut u = Bits { i: 1 }; { let mut add = |n: u32| unsafe { u.i += n; u.f[0] }; assert!(add(2) == 3 && add(254) == 1); } assert!(unsafe { u.i } == 257);
    #[derive(Clone, Copy)] union L { a: u16, b: (u8, u8) } let l = L { b: (1, 1) }; let l2 = l.clone(); assert!(unsafe { l2.a } == 257);
    let union = 3; assert!(union == 3);
    let f = move || unsafe { l.b.0 }; assert!(f() == 1 && size_of_val(&f) == 2);
}
use core::mem::size_of_val;
trait Has { type A; } impl Has for u8 { type A = i64; }
#[derive(Clone, Copy)] struct OfProj<X: Has>(X::A, Option<X::A>);
#[allow(dead_code)] fn twice(x: OfProj<u8>) -> i64 { let y = x; x.0 + y.0 }
