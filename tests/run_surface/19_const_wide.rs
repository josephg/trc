// Const parameters of 128 bits, and arrays of floats and of these.
struct A<const N: u128>;
struct B<const N: i128, const M: u8>;
impl<const N: u128> A<N> { const HALF: u128 = N / 2; fn get(&self) -> u128 { N } fn hi() -> u64 { (N >> 64) as u64 } }
impl<const N: i128, const M: u8> B<N, M> { fn sum(self) -> i128 { N + M as i128 } }
impl A<7> { fn seven(&self) -> bool { true } }
fn f<const N: i128>() -> i128 { N }
fn neg<const N: i128>(b: &B<N, 1>) -> bool { N < 0 }
const BIG: u128 = 1 << 100;
trait Is { const V: u32; }
impl Is for A<0x1_0000_0000_0000_0000> { const V: u32 = 1; }
impl Is for A<0> { const V: u32 = 2; }
fn is<T: Is>(_: T) -> u32 { T::V }
fn total<T: Copy + std::ops::Add<Output = T>, const N: usize>(a: [T; N], z: T) -> T { let mut s = z; for x in a { s = s + x; } s }
fn same<T: PartialEq, const N: usize>(a: &[T; N], b: &[T; N]) -> bool { a == b }
fn main() {
    assert!(A::<BIG>.get() == 1 << 100 && A::<340282366920938463463374607431768211455>::hi() == u64::MAX);
    assert!(A::<{ BIG * 3 }>::HALF == 3 << 99 && A::<7>.seven() && A::<{ 6 + 1 }>.seven());
    assert!(B::<-5, 2>.sum() == -3 && B::<{ i128::MIN }, 1>.sum() == i128::MIN + 1);
    assert!(f::<-1>() == -1 && f::<{ 1 << 90 }>() == 1 << 90 && neg(&B::<-9, 1>) && !neg(&B::<9, 1>));
    assert!(is(A::<0x1_0000_0000_0000_0000>) == 1 && is(A::<0>) == 2);
    assert!(total([1.5, 2.5, -1.0], 0.0) == 3.0 && total([1.5f32; 4], 1.0) == 7.0);
    assert!(total([1u128 << 80, 1, 2], 0) == (1 << 80) + 3 && total([-1i128; 5], 1) == -4);
    assert!(same(&[0.5, 1.5], &[0.5, 1.5]) && !same(&[f64::NAN], &[f64::NAN]) && [0.0] == [-0.0]);
    assert!([1u128, 2] < [1, 3] && [1u128 << 70; 2] == [1 << 70; 2] && [1.0, 2.0] < [1.0, 3.0]);
    let a = [1.25f32, 2.5].map(|x| x as f64 * 2.0);
    assert!(a == [2.5, 5.0]);
    let b = [3u8, 4].map(|x| (x as i128) << 100);
    assert!(b[1] == 1 << 102);
    let c: [u128; 3] = std::array::from_fn(|i| i as u128 + u64::MAX as u128);
    assert!(c.iter().fold(0, |s, x| s + *x) == 3 * u64::MAX as u128 + 3);
}
