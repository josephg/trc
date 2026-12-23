// `[x; N]` with an `x` in memory, of sizes that are those of numbers and others; what is not set is not written.
use std::{hint::black_box as bb, mem::MaybeUninit};
#[derive(Clone, Copy, PartialEq, Debug)] struct A<const N: usize>([u8; N]);
#[derive(Clone, Copy, PartialEq, Debug)] struct P(u16, u16); #[derive(Clone, Copy, PartialEq, Debug)] struct F(f32, f32); #[derive(Clone, Copy, PartialEq, Debug)] struct T(u64, u32, u8);
#[inline(never)] fn fill<T: Copy, const N: usize>(x: T) -> [T; N] { [x; N] }
#[inline(never)] fn part<T: Copy + PartialEq, const N: usize>(x: T, y: T) -> bool { let mut a = [[y; 3], [y; 3]]; let b = [x; N]; a[1] = [x; 3]; a[0] == [y; 3] && a[1] == [x; 3] && b.iter().all(|z| *z == x) }
fn sizes<const N: usize>() -> bool {
    let mut a = [0; N]; for i in 0..N { a[i] = bb(i as u8 * 3 + 1); } let x = A(a); let y = A([bb(255); N]);
    fill::<_, 1>(x).iter().chain(&fill::<_, 2>(x)).chain(&fill::<_, 3>(x)).chain(&fill::<_, 7>(x)).chain(&fill::<_, 17>(x)).chain(&fill::<_, 200>(x)).all(|z| *z == x) && fill::<_, 0>(x).len() == 0 && part::<_, 5>(x, y) && part::<_, 33>(x, y)
}
fn main() {
    println!("{} {} {} {} {} {} {}", sizes::<1>(), sizes::<2>(), sizes::<3>(), sizes::<4>(), sizes::<5>(), sizes::<7>(), sizes::<8>());
    println!("{} {} {} {} {} {}", sizes::<9>(), sizes::<12>(), sizes::<16>(), sizes::<24>(), sizes::<31>(), sizes::<64>());
    println!("{:?} {:?} {:?}", fill::<_, 3>(P(bb(1), 65535)), fill::<_, 3>(F(bb(1.5), -0.0)), fill::<_, 2>(T(1, bb(2), 3)));
    let mut b: [MaybeUninit<u8>; 1024] = [MaybeUninit::uninit(); 1024]; b[bb(1000)].write(7); let mut c = [MaybeUninit::<T>::uninit(); 40]; c[bb(39)] = MaybeUninit::new(T(4, 5, 6));
    println!("{} {:?}", unsafe { b[1000].assume_init() }, unsafe { c[39].assume_init() });
}
