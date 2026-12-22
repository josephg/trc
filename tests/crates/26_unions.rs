// Unions of another crate: generic, with a constant, a macro that makes one, and one that is dropped.
//@ a.rs
use core::mem::ManuallyDrop;
#[derive(Clone, Copy)] pub union Bits { pub i: u32, pub b: [u8; 4], h: (u16, u16) }
impl Bits { pub const ONE: Bits = Bits { i: 1 }; pub const fn new(i: u32) -> Bits { Bits { i } } pub fn low(&self) -> u16 { unsafe { self.h.0 } } }
pub union Slot<T, const N: usize> { pub all: ManuallyDrop<[T; N]>, pub next: *const u8, pub none: () }
impl<T, const N: usize> Slot<T, N> { pub fn new(a: [T; N]) -> Self { Slot { all: ManuallyDrop::new(a) } } pub unsafe fn take(self) -> [T; N] { ManuallyDrop::into_inner(self.all) } }
pub static mut DROPS: u32 = 0;
pub struct D(pub u32); impl Drop for D { fn drop(&mut self) { unsafe { DROPS += self.0; } } }
pub union Own { pub d: ManuallyDrop<D>, pub n: u32 } impl Drop for Own { fn drop(&mut self) { unsafe { ManuallyDrop::drop(&mut self.d); } } }
#[macro_export] macro_rules! pun { ($n:ident, $a:ty, $b:ty) => { union $n { a: $a, b: $b } impl $n { fn get(a: $a) -> $b { unsafe { $n { a }.b } } } }; }
//@ main.rs: a io
use a::*;
pun! { Fi, f32, u32 }
fn main() {
    assert!(Bits::ONE.low() == 1 && unsafe { Bits::new(0x0201).b } == [1, 2, 0, 0] && Fi::get(1.0) == 0x3f80_0000);
    { let s = Slot::new([D(1), D(2)]); let _t = Slot::<D, 3> { none: () }; let [x, y] = unsafe { s.take() }; assert!(x.0 + y.0 == 3); } assert!(unsafe { DROPS } == 3);
    { let mut o = Own { n: 1 }; o.d = core::mem::ManuallyDrop::new(D(4)); } assert!(unsafe { DROPS } == 7);
    match Bits::new(7) { b if b.low() == 8 => {} b => { assert!(b.low() == 7); io::s("ok\n"); } }
}
//@ expected
ok
