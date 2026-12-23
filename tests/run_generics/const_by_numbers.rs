// Constants of types whose sizes are equal have equal values only if nothing but the sizes goes into them.
use std::alloc::Layout;
struct A(u64);
struct B([u32; 2]);
struct C(f64);
trait Of: Sized {
    const TAG: u32;
    const SIZE: usize = size_of::<Self>();
    const PAIR: (usize, usize) = (Self::SIZE, align_of::<Self>());
    const TAGGED: (usize, u32) = (Self::SIZE, Self::TAG);
    const NAME: (usize, fn() -> &'static str) = (Self::SIZE, std::any::type_name::<Self>);
    const REF: &'static [usize; 2] = &[Self::SIZE, Self::SIZE + 1];
    const EACH: usize = if Self::SIZE == 0 { 7 } else { 100 / size_of::<Self>() + twice::<Self>() };
    const OK: () = assert!(size_of::<Self>() < 100);
    const DROPS: (usize, bool) = (Self::SIZE, std::mem::needs_drop::<Self>());
    const NONE: Option<Self> = None;
    const WAY: fn() -> u32 = || Self::TAG;
}
const fn twice<T: Of>() -> usize { size_of::<T>() * 2 + T::TAG as usize }
impl Of for A { const TAG: u32 = 1; }
impl Of for B { const TAG: u32 = 2; }
impl Of for C { const TAG: u32 = 3; }
impl Of for () { const TAG: u32 = 4; }
impl Of for Box<u8> { const TAG: u32 = 5; }
struct N<const K: usize>;
impl<const K: usize> N<K> {
    const DOWN: usize = if K == 0 { 0 } else { 3 * K };
    const SQ: (usize, usize) = (K, K * K);
}
fn show<T: Of>() {
    T::OK;
    println!("{:?} {:?} {:?} {} {} {:?} {} {} {:?}", T::PAIR, T::TAGGED, T::REF, T::EACH, T::NAME.1().rsplit(':').next().unwrap(), T::DROPS, T::NONE.is_none(), (T::WAY)(), Layout::new::<T>());
}
fn main() {
    show::<A>();
    show::<B>();
    show::<C>();
    show::<()>();
    show::<Box<u8>>();
    println!("{} {} {:?} {:?}", N::<0>::DOWN, N::<5>::DOWN, N::<4>::SQ, N::<5>::SQ);
}
