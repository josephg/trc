// Arguments of generic associated types in the middle of a path.
trait H { fn h() -> u32; const C: u32; } struct W<T>(T); impl<T> H for W<T> { fn h() -> u32 { core::mem::size_of::<T>() as u32 } const C: u32 = 10 + core::mem::size_of::<T>() as u32; }
struct N<const K: usize>; impl<const K: usize> H for N<K> { fn h() -> u32 { K as u32 } const C: u32 = K as u32 * 2; }
trait F { type O<T>: H; type A<const K: usize>: H; type L<'a>: H; fn me() -> u32 { Self::O::<u64>::h() + Self::A::<5>::C } }
struct X; impl F for X { type O<T> = W<T>; type A<const K: usize> = N<K>; type L<'a> = W<&'a u8>; }
fn g<G: F>() -> u32 { G::O::<u8>::h() * 100 + <G as F>::O::<u16>::h() * 10 + G::A::<7>::C + <G as F>::O::<u8>::C + G::L::<'static>::h() * 0 + <G::O::<u8>>::h() }
fn main() { assert!(g::<X>() == 100 + 20 + 14 + 11 + 1); assert!(<X as F>::A::<3>::h() == 3 && <X as F>::O::<u32>::C == 14 && <X as F>::O::<(u8, u8)>::h() == 2 && X::me() == 18); let f = <X as F>::O::<u64>::h; assert!(f() == 8); }
