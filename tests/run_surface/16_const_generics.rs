extern "C" { fn putchar(c: i32) -> i32; }
fn d(n: i32) { if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); } }
fn w(n: i32) { if n < 0 { unsafe { putchar(45); } w(-n); return; } d(n); unsafe { putchar(32); } }
#[derive(Clone, Copy, PartialEq, Debug)] struct A<T, const N: usize> { a: [T; N], n: u8 }
#[derive(Clone, PartialEq)] enum Either<const L: char, const B: bool> { X(i32), Y }
struct Buf<const N: usize = 4, T = u8>([T; N]); struct Two<const N: usize, const M: usize = N>([u8; N], [u16; M]);
type Arr<const N: usize> = [i32; N]; type Pair<T, const N: usize> = ([T; N], [T; N]);
const SEVEN: usize = 7; const FNV: i8 = -5;
impl<T: Copy, const N: usize> A<T, N> {
    const LEN: usize = N; const TWICE: usize = N * 2;
    fn new(x: T) -> Self { A { a: [x; N], n: N as u8 } }
    fn get(&self, i: usize) -> T { self.a[i] }
    fn len(&self) -> usize { N + self.a.len() }
    fn map<U: Copy, const K: usize>(&self, u: U) -> A<U, K> { A::new(u) }
    fn slice(&self) -> &[T] { &self.a }
}
impl A<u8, 3> { fn only3(&self) -> i32 { 333 } }
trait Size { const S: usize; fn size(&self) -> usize; } impl<T, const N: usize> Size for [T; N] { const S: usize = N; fn size(&self) -> usize { N * 10 } }
trait Get<const I: usize> { fn at(&self) -> i32; } impl Get<0> for (i32, i32) { fn at(&self) -> i32 { self.0 } } impl Get<1> for (i32, i32) { fn at(&self) -> i32 { self.1 } }
fn sum<const N: usize>(a: [i32; N]) -> i32 { let mut s = 0; let mut i = 0; while i < N { s += a[i]; i += 1; } s }
fn sumr<const N: usize>(a: &[i32; N]) -> i32 { sum(*a) + N as i32 }
fn sg<const X: i64>() -> i64 { X * 2 } fn ch<const C: char>() -> char { C } fn bo<const B: bool>() -> i32 { if B { 1 } else { 0 } } fn by<const B: u8>() -> u8 { B } fn i8s<const X: i8>() -> i32 { X as i32 }
fn mk<T: Copy, const N: usize>(x: T) -> [T; N] { [x; N] } fn zero<const N: usize>() -> [i32; N] { [0; N] }
fn pass<const N: usize>(a: Arr<N>) -> Pair<i32, N> { (a, a) }
fn rec<const N: usize>(n: i32) -> i32 { if n == 0 { N as i32 } else { rec::<N>(n - 1) + 1 } }
fn nested<const N: usize, const M: usize>(a: [[u8; N]; M]) -> usize { let mut s = 0; let mut i = 0; while i < M { let mut j = 0; while j < N { s += a[i][j] as usize; j += 1; } i += 1; } s * 100 + N * 10 + M }
struct D(i32); impl Drop for D { fn drop(&mut self) { w(self.0); } }
struct Dr<const N: usize>; impl<const N: usize> Drop for Dr<N> { fn drop(&mut self) { w(N as i32 + 1000); } }
fn eat<T, const N: usize>(a: [T; N]) -> usize { let b = a; b.len() }
fn eq<T: PartialEq + Copy, const N: usize>(a: A<T, N>, b: A<T, N>) -> bool { a == b }
fn cl<const N: usize>(k: usize) -> usize { let f = |x: usize| x + N; f(k) + (|| N)() }
fn inl<const N: usize>() -> usize { const { N * 3 + 1 } }
fn stat<const N: usize>() -> &'static usize { &N }
fn wh<T, const N: usize>(x: T) -> usize where [T; N]: Size { let _ = &x; <[T; N]>::S }
fn first<'a, T, const N: usize>(a: &'a [T; N]) -> Option<&'a T> { if N == 0 { None } else { Some(&a[0]) } }
fn main() {
    w(sum([1, 2, 3])); w(sum([])); w(sumr(&[4, 5])); w(sum::<4>([1; 4])); w(sg::<-3>() as i32); w(sg::<{ 1 << 40 }>() as i32); w(ch::<'x'>() as i32); w(bo::<true>()); w(bo::<{ 1 > 2 }>()); w(by::<b'a'>() as i32); w(i8s::<-7>()); w(i8s::<FNV>()); w(rec::<{ SEVEN + 1 }>(3)); w(rec::<SEVEN>(1));
    let a: A<u8, 3> = A::new(9); w(a.get(2) as i32); w(a.len() as i32); w(a.only3()); w(a.n as i32); w(a.slice().len() as i32); let b = a.map::<i64, 5>(-1); w(b.a[4] as i32); w(b.len() as i32); let c: A<char, 2> = a.map('c'); w(c.a[1] as i32); w(A::<u8, 6>::LEN as i32); w(<A<(), 6>>::TWICE as i32);
    w((a == a) as i32); w((a == A::new(1)) as i32); w(eq(b, b) as i32); let d = a.clone(); w(d.a[0] as i32);
    let e: [u8; 5] = mk(3); w(e[4] as i32); let z = zero::<3>(); w(sum(z)); let (p, q) = pass([1, 2]); w(sum(p) + sum(q)); w([1u8; 9].size() as i32); w(<[(); 11] as Size>::S as i32);
    w(<(i32, i32) as Get<0>>::at(&(5, 6))); w(<(i32, i32) as Get<1>>::at(&(5, 6))); w(Get::<1>::at(&(7, 8))); w(nested([[1, 2, 3], [4, 5, 6]]) as i32);
    let bu: Buf = Buf([1, 2, 3, 4]); w(bu.0[3] as i32); let bv: Buf<2> = Buf([7, 8]); w(bv.0[1] as i32); let bw: Buf<1, i64> = Buf([-9]); w(bw.0[0] as i32); let t: Two<3> = Two([1, 2, 3], [4, 5, 6]); w(t.1[2] as i32); let t: Two<1, 2> = Two([1], [4, 5]); w((t.1[1] + t.0[0] as u16) as i32);
    w(eat([D(1), D(2)]) as i32); { let _x = Dr::<5>; let _y: Dr<6> = Dr; } w(eat::<D, 0>([]) as i32); w(cl::<4>(10) as i32); w(inl::<5>() as i32); w(*stat::<12>() as i32); w(wh::<u8, 13>(1) as i32); w(first(&[8, 9]).copied().unwrap_or(0)); w(first::<i32, 0>(&[]).is_none() as i32);
    let y: Either<'a', true> = Either::X(4); w(if y == Either::Y { 1 } else { 2 }); let inf: [i32; _] = [1, 2, 3]; w(inf.len() as i32); let v = A::<_, 2> { a: [1u16, 2], n: 0 }; w(v.a[1] as i32); w(core::mem::size_of::<A<u32, 7>>() as i32);
}
