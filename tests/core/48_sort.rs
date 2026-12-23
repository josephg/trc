// Sorting, by each of the ways there are.
use std::mem::size_of_val;
extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: usize) { if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
fn end() { pc(b' '); }
trait Len { fn len_(&self) -> usize; fn bump(&mut self) {} }
impl Len for str { fn len_(&self) -> usize { self.len() } }
impl Len for [u8] { fn len_(&self) -> usize { self.len() } fn bump(&mut self) { self[0] += 1; } }
impl Len for u8 { fn len_(&self) -> usize { *self as usize } fn bump(&mut self) { *self += 1; } }
impl<T: Len + ?Sized> Len for &T { fn len_(&self) -> usize { (**self).len_() + 100 } }
mod r1 { use super::*; struct R(u64); impl R { fn n(&mut self) -> usize { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) as usize } } fn h<T, F: Fn(&T) -> usize>(v: &[T], f: F) { let mut x = 7usize; for e in v { x = x.wrapping_mul(31).wrapping_add(f(e)); } num(x % 1000003); pc(b' '); } pub fn main() { let mut r = R(5); for n in [0, 1, 2, 3, 7, 15, 20, 21, 33, 50, 64, 100, 257, 1000, 5000] { let a: Vec<usize> = (0..n).map(|_| r.n() % 200).collect(); let mut b = a.clone(); b.sort(); h(&b, |x| *x); let mut b = a.clone(); b.sort_unstable(); h(&b, |x| *x); let mut p: Vec<(u8, usize)> = a.iter().enumerate().map(|(i, x)| ((*x % 7) as u8, i)).collect(); p.sort_by_key(|x| x.0); h(&p, |x| x.1); p.sort_by(|a, b| b.0.cmp(&a.0)); h(&p, |x| x.1); let mut q: Vec<Box<usize>> = a.iter().map(|x| Box::new(*x)).collect(); q.sort(); h(&q, |x| **x); q.sort_unstable_by(|a, b| b.cmp(a)); h(&q, |x| **x); let mut c = a.clone(); c.sort_by_cached_key(|x| x % 10); h(&c, |x| *x); let mut u: Vec<u8> = a.iter().map(|x| *x as u8).collect(); u.sort_unstable(); h(&u, |x| *x as usize); u.reverse(); u.sort(); h(&u, |x| *x as usize); if n > 0 { let mut d = a.clone(); let (_, m, _) = d.select_nth_unstable(n / 2); num(*m); } } } }
mod r2 { use super::*; struct D(usize, usize); impl Drop for D { fn drop(&mut self) { unsafe { N += self.0; } } } static mut N: usize = 0; pub fn main() { { let mut v: Vec<D> = (0..100usize).map(|i| D(i * 37 % 101, i)).collect(); v.sort_by(|a, b| a.0.cmp(&b.0)); for w in v.windows(2) { assert!(w[0].0 <= w[1].0); } v.sort_unstable_by_key(|x| x.1); num(v[50].1); num(v.len()); } num(unsafe { N }); let mut f = vec![2.5f64, -1.0, 9.0, 0.0]; f.sort_by(|a, b| a.partial_cmp(b).unwrap()); for x in &f { num((*x + 1.0) as usize); } let mut z = vec![(); 100]; z.sort(); num(z.len()); let mut asc: Vec<u32> = (0..3000).collect(); asc.sort(); asc.reverse(); asc.sort(); num(asc[2999] as usize); let v: Vec<u8> = b"abC"[..].to_ascii_uppercase(); num(v[0] as usize); num([1u8, 2].repeat(3).len()); } }
fn main() { r1::main(); end(); r2::main(); end(); }
