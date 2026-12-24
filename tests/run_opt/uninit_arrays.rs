// `[const { MaybeUninit::uninit() }; N]` writes nothing; what is written to it after that stays, also in the next round of a loop.
use std::mem::MaybeUninit as M;
#[inline(never)] fn some<T: Copy, const N: usize>(t: T, k: usize) -> T { let mut a = [const { M::<T>::uninit() }; N]; a[k].write(t); let b = a; unsafe { b[k].assume_init() } }
#[inline(never)] fn beside<const N: usize>(n: u32) -> u32 {
    let mut sum = 0;
    for i in 0..n { let kept = [i; 4]; let mut a = [const { M::<u32>::uninit() }; N]; for x in &mut a { x.write(i + kept[3]); } sum += a.iter().map(|x| unsafe { x.assume_init() }).sum::<u32>() + kept[0]; }
    sum
}
#[inline(never)] fn zeroed<const N: usize>() -> [M<u16>; N] { [const { M::<u16>::zeroed() }; N] }
#[inline(never)] fn given<const N: usize>() -> [M<u8>; N] { [const { M::new(7u8) }; N] }
fn main() {
    println!("{} {} {:?}", some::<_, 9>(5u8, 8), some::<_, 3>(1u64 << 40, 1), some::<_, 5>((1u8, 2u32), 4));
    println!("{} {}", beside::<3>(5), beside::<16>(3));
    println!("{:?} {:?}", zeroed::<4>().map(|x| unsafe { x.assume_init() }), given::<5>().map(|x| unsafe { x.assume_init() }));
    let mut it = (0..20u32).filter_map(|x| (x % 3 == 0).then_some(x * 2)); let l: [Option<u32>; 4] = std::array::from_fn(|_| it.next()); println!("{l:?} {:?}", std::array::from_fn::<_, 6, _>(|i| i.to_string()));
}
