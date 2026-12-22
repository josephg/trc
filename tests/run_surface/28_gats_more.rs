// Lending iterators, constants as lengths, types known only in the instance. The same over two crates: tests/crates/23_gats_more.rs.
pub trait Lend {
    type Item<'a> where Self: 'a;
    fn next(&mut self) -> Option<Self::Item<'_>>;
    // Provided methods that use the type.
    fn nth(&mut self, n: usize) -> Option<Self::Item<'_>> { for _ in 0..n { if self.next().is_none() { return None; } } self.next() }
    fn each<F: FnMut(Self::Item<'_>)>(&mut self, mut f: F) -> usize { let mut n = 0; while let Some(x) = self.next() { f(x); n += 1; } n }
    fn fold<B>(&mut self, b: B, f: impl Fn(B, Self::Item<'_>) -> B) -> B { let mut b = b; while let Some(x) = self.next() { b = f(b, x); } b }
    fn last_two(&mut self) -> bool where Self: Sized { let mut c = Count(self, 0); while c.next().is_some() {} c.1 >= 2 }
}
pub struct Windows<'s, T> { pub s: &'s mut [T], pub at: usize, pub n: usize }
impl<'s, T> Lend for Windows<'s, T> {
    type Item<'a> = &'a mut [T] where Self: 'a;
    fn next(&mut self) -> Option<Self::Item<'_>> { let i = self.at; self.at += 1; if i + self.n > self.s.len() { None } else { Some(&mut self.s[i..i + self.n]) } }
}
pub struct Owner<T, const N: usize> { pub s: [T; N], pub at: usize, pub n: usize }
impl<T, const N: usize> Lend for Owner<T, N> { type Item<'a> = &'a mut [T] where T: 'a; fn next(&mut self) -> Option<&mut [T]> { let i = self.at; self.at += 1; if i + self.n > N { None } else { Some(&mut self.s[i..][..self.n]) } } }
// One around another: what it gives is known only in the instance.
pub struct Count<'l, L>(pub &'l mut L, pub usize);
impl<'l, L: Lend> Lend for Count<'l, L> { type Item<'a> = (usize, L::Item<'a>) where Self: 'a; fn next(&mut self) -> Option<(usize, L::Item<'_>)> { let n = self.1; self.1 += 1; match self.0.next() { Some(x) => Some((n, x)), None => { self.1 = n; None } } } }

// A constant parameter as a length.
pub trait Blocks { type Block<const N: usize>; const PAD: u8; fn block<const N: usize>(&self, at: usize) -> Self::Block<N>; fn pair<const N: usize>(&self) -> (Self::Block<N>, Self::Block<N>) { (self.block(0), self.block::<N>(N)) } }
impl Blocks for [u8] { type Block<const N: usize> = [u8; N]; const PAD: u8 = 9; fn block<const N: usize>(&self, at: usize) -> [u8; N] { let mut r = [Self::PAD; N]; for i in 0..N { if at + i < self.len() { r[i] = self[at + i]; } } r } }
pub struct Wide<B>(pub B);
impl<B: Blocks> Blocks for Wide<B> { type Block<const N: usize> = [B::Block<N>; 2]; const PAD: u8 = B::PAD; fn block<const M: usize>(&self, at: usize) -> [B::Block<M>; 2] { [self.0.block(at), self.0.block(at + 1)] } }

// Only known in the instance, in fields, locals and results.
pub trait Family { type Of<T>; fn mk<T>(t: T) -> Self::Of<T>; fn get<T: Copy>(o: &Self::Of<T>) -> T; }
pub struct Store<F: Family, T> { pub a: F::Of<T>, pub b: [F::Of<u16>; 2], pub n: u8 }
impl<F: Family, T: Copy> Store<F, T> { pub fn new(t: T) -> Self { Store { a: F::mk(t), b: [F::mk(1), F::mk(2)], n: 3 } } pub fn all(&self) -> (T, u32) { let o = F::mk(self.n); (F::get(&self.a), F::get(&self.b[0]) as u32 + F::get(&self.b[1]) as u32 + F::get(&o) as u32) } }
pub struct Bare; impl Family for Bare { type Of<T> = T; fn mk<T>(t: T) -> T { t } fn get<T: Copy>(o: &T) -> T { *o } }
pub struct Tagged; impl Family for Tagged { type Of<T> = (u64, T, u8); fn mk<T>(t: T) -> (u64, T, u8) { (1, t, 2) } fn get<T: Copy>(o: &(u64, T, u8)) -> T { o.1 } }
struct Bytes([u8; 6]);
impl Blocks for Bytes { type Block<const N: usize> = [u8; N]; const PAD: u8 = 7; fn block<const N: usize>(&self, at: usize) -> [u8; N] { self.0[..].block(at) } }
struct Digits(u32); impl Lend for Digits { type Item<'a> = u32; fn next(&mut self) -> Option<u32> { if self.0 == 0 { None } else { let d = self.0 % 10; self.0 /= 10; Some(d) } } }
struct Droppy(u32); impl Drop for Droppy { fn drop(&mut self) { unsafe { DROPS += self.0; } } } static mut DROPS: u32 = 0;
fn sums<L: Lend>(l: &mut L, f: impl Fn(L::Item<'_>) -> i64) -> i64 { let mut s = 0; while let Some(x) = l.next() { s += f(x); } s }
fn main() {
    let mut v = [1i64, 2, 3, 4, 5];
    let mut o = Owner { s: v, at: 0, n: 2 };
    let n = o.each(|w| { w[1] += w[0]; w.swap(0, 1); });
    v = o.s;
    assert!(n == 4 && v == [3, 4, 5, 6, 1]);
    { let mut w = Windows { s: &mut v, at: 0, n: 3 }; let x = w.nth(1).unwrap(); x[0] = 0; assert!(x.len() == 3 && x[2] == 6); assert!(w.nth(5).is_none()); }
    assert!(Owner { s: v, at: 0, n: 1 }.fold(0, |a, w| a + w[0]) == 15 && Digits(123).fold(1, |a, d| a * d) == 6);
    { let mut w = Windows { s: &mut v, at: 0, n: 2 }; let mut c = Count(&mut w, 10); let (i, x) = c.next().unwrap(); assert!(i == 10 && x[0] == 3); while let Some((i, x)) = c.next() { x[0] = i as i64; } assert!(c.1 == 14); }
    assert!(v == [3, 11, 12, 13, 1] && Digits(12).last_two() && !Digits(1).last_two());
    assert!(sums(&mut Digits(405), |d| d as i64) == 9);
    let b = Bytes([1, 2, 3, 4, 5, 6]);
    assert!(b.block::<4>(4) == [5, 6, 9, 9] && b.pair::<3>() == ([1, 2, 3], [4, 5, 6]) && b.pair::<0>() == ([], []));
    let (p, q) = Wide(Wide(b)).pair::<2>();
    assert!(p == [[[1, 2], [2, 3]], [[2, 3], [3, 4]]] && q[1][1] == [5, 6] && std::mem::size_of_val(&p) == 8);
    let x: <Bytes as Blocks>::Block<2> = [1; 2]; assert!(x.len() == 2);
    assert!(Store::<Bare, char>::new('x').all() == ('x', 6) && Store::<Tagged, [i32; 3]>::new([1, 2, 3]).all() == ([1, 2, 3], 6));
    { let _t: <Tagged as Family>::Of<Droppy> = Tagged::mk(Droppy(4)); let _b = Bare::mk(Droppy(3)); } assert!(unsafe { DROPS } == 7);
}
