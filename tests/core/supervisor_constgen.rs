use std::ops::{Add, Index, IndexMut, Mul};
extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: i64) { num(n); pc(b' '); }
#[derive(Clone, Copy, PartialEq, Debug)] struct Mat<const R: usize, const C: usize>([[f64; C]; R]);
impl<const R: usize, const C: usize> Mat<R, C> { const CELLS: usize = R * C; fn zero() -> Self { Mat([[0.0; C]; R]) } fn t(&self) -> Mat<C, R> { let mut m = Mat::zero(); for i in 0..R { for j in 0..C { m[(j, i)] = self[(i, j)]; } } m } }
impl<const R: usize, const C: usize> Index<(usize, usize)> for Mat<R, C> { type Output = f64; fn index(&self, (i, j): (usize, usize)) -> &f64 { &self.0[i][j] } } impl<const R: usize, const C: usize> IndexMut<(usize, usize)> for Mat<R, C> { fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut f64 { &mut self.0[i][j] } }
impl<const R: usize, const K: usize, const C: usize> Mul<Mat<K, C>> for Mat<R, K> { type Output = Mat<R, C>; fn mul(self, o: Mat<K, C>) -> Mat<R, C> { let mut m = Mat::zero(); for i in 0..R { for j in 0..C { for k in 0..K { m[(i, j)] += self[(i, k)] * o[(k, j)]; } } } m } }
struct D(i64); impl Drop for D { fn drop(&mut self) { pc(b'~'); out(self.0); } }
struct Ring<T, const N: usize = 3> { a: [Option<T>; N], at: usize, n: usize }
impl<T, const N: usize> Ring<T, N> { const NONE: Option<T> = None; fn new() -> Self { Ring { a: [Self::NONE; N], at: 0, n: 0 } } fn push(&mut self, t: T) -> Option<T> { let i = (self.at + self.n) % N; if self.n == N { let r = self.a[self.at].replace(t); self.at = (self.at + 1) % N; r } else { self.a[i] = Some(t); self.n += 1; None } } }
struct Flag<const B: bool, const CH: char>; trait Nm { fn nm() -> i64; } impl<const CH: char> Nm for Flag<true, CH> { fn nm() -> i64 { CH as i64 } } impl<const CH: char> Nm for Flag<false, CH> { fn nm() -> i64 { -(CH as i64) } }
fn sum<T: Copy + Add<Output = T> + Default, const N: usize>(a: [T; N]) -> T { a.into_iter().fold(T::default(), |x, y| x + y) } fn first<const N: usize>(a: &[u8]) -> Option<&[u8; N]> { if a.len() < N { None } else { Some(unsafe { &*(a.as_ptr() as *const [u8; N]) }) } }
const fn sq(n: usize) -> usize { n * n } struct Buf<const N: i32>; impl<const N: i32> Buf<N> { const V: i32 = N * 2 - 1; fn v(self) -> i32 { Self::V } } mod o { pub const K: usize = 4; }
fn main() {
    let a = Mat([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]); let p = a * a.t(); out(p[(0, 0)] as i64); out(p[(1, 1)] as i64); out(Mat::<2, 3>::CELLS as i64); out((a.t().t() == a) as i64); pc(b'\n');
    { let mut r: Ring<D> = Ring::new(); for i in 1..=4 { if let Some(d) = r.push(D(i)) { out(d.0 * 100); } } pc(b'|'); } pc(b'\n');
    out(Flag::<true, 'a'>::nm() + <Flag<false, '\n'> as Nm>::nm()); out(sum([1, 2, 3])); out(sum([0.5; { sq(3) }]) as i64); out(sum([1i128 << 90; o::K]) as i64); out(first::<3>(b"hello").unwrap()[2] as i64); out(first::<9>(b"hello").is_none() as i64); out(Buf::<{ -3 }>.v() as i64 + Buf::<7>.v() as i64); pc(b'\n');
    for D(x) in [D(5), D(6)].map(|d| D(d.0 + 10)).iter() { out(*x); } let mut it = [D(7), D(8), D(9)].into_iter(); let f = it.next_back(); out(f.as_ref().unwrap().0); drop(it); pc(b'|'); drop(f); out(([1, 2, 3] == [1, 2, 3]) as i64 + ([[1u8; 2]; 2] < [[1, 1], [1, 2]]) as i64); let v = std::array::from_fn::<_, 5, _>(|i| i * i); out(v.iter().sum::<usize>() as i64); let [x, .., y] = v; out((x + y) as i64); for (i, s) in ["a", "bcd"].into_iter().enumerate() { out((i + s.len()) as i64); } pc(b'\n');
}
