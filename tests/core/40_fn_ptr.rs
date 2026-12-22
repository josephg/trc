// Comparison of fn pointers, alone and in other types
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
mod f1 { use super::*; use std::cell::Cell; fn a(x: u8) -> u8 { x } fn b(x: u8) -> u8 { x + 1 } pub fn main() { let (p, q): (fn(u8) -> u8, fn(u8) -> u8) = (a, b); num((p == p) as usize); num((p == q) as usize); num((Some(p) == Some(p)) as usize); num((Some(p) != Some(q)) as usize); num(((p, 1) == (q, 1)) as usize); num(([p, q] == [p, q]) as usize); num((&p == &p) as usize); } }
mod f2 { use super::*; #[derive(PartialEq, Eq, Clone, Copy)] struct S { f: fn(u8), n: u8 } fn g(_: u8) {} fn h(x: u8) { num(x as usize) } pub fn main() { let s = S { f: g, n: 1 }; num((s == s) as usize); num((s == S { f: h, n: 1 }) as usize); num((s == S { f: g, n: 2 }) as usize); } }
mod f3 { use super::*; fn g(_: u8) {} fn h(_: u8) {} pub fn main() { let (p, q): (fn(u8), fn(u8)) = (g, h); num(std::ptr::fn_addr_eq(p, p) as usize); num(std::ptr::fn_addr_eq(p, q) as usize); let r: extern "C" fn(u8) = k; num(std::ptr::fn_addr_eq(p, r) as usize); } extern "C" fn k(_: u8) { let _ = 5; } }
mod f4 { use super::*; fn eq<T: PartialEq>(a: T, b: T) -> bool { a == b } fn cm<T: Ord>(a: T, b: T) -> bool { a <= b || b <= a } fn g(_: &u8) {} pub fn main() { let p: fn(&u8) = g; num(eq(p, p) as usize); num(cm(p, p) as usize); num(cm((p, 1), (p, 2)) as usize); } }
mod f5 { use super::*; trait T { fn n(&self) -> usize; } impl T for fn() { fn n(&self) -> usize { 1 } } impl T for &u8 { fn n(&self) -> usize { 2 } } pub fn main() { let x = &5; num((x == &5) as usize); let y = Some(&7u8); num((y == Some(&7)) as usize); let z = None; num((z == Some(3u8)) as usize); let v = [Some(1), None]; num((v[0] == v[1]) as usize); } }
mod f6 { use super::*; struct P; impl PartialEq<u8> for P { fn eq(&self, o: &u8) -> bool { *o == 3 } } struct Q<T>(T); impl<T: PartialEq> PartialEq for Q<T> { fn eq(&self, o: &Q<T>) -> bool { self.0 == o.0 } } pub fn main() { num((P == 3) as usize); num((Q(1) == Q(1)) as usize); let f: fn() = main; num((Q(f) == Q(f)) as usize); } }
mod f11 { use super::*; use std::hash::*; struct H(u64); impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0 * 31 + *x as u64; } } } pub fn main() { let f: fn() = main; let (mut a, mut b) = (H(0), H(0)); f.hash(&mut a); (f as usize).hash(&mut b); num((a.finish() == b.finish()) as usize); } }
mod f13 { use super::*; #[derive(PartialEq, PartialOrd, Debug, Clone, Hash, Eq, Ord)] struct C<F>(F, u8); pub fn main() { let f: fn() = main; num((C(f, 1) < C(f, 2)) as usize); num((C(f, 1).cmp(&C(f, 1)) == std::cmp::Ordering::Equal) as usize); } }
mod f14 { use super::*; pub fn main() { let f: fn(&u8) -> &u8 = |x| x; let l = [f; 3]; num((l == [f, f, f]) as usize); num((l[..] == l[1..]) as usize); } }
fn main() { f1::main(); end(); f2::main(); end(); f3::main(); end(); f4::main(); end(); f5::main(); end(); f6::main(); end(); f11::main(); end(); f13::main(); end(); f14::main(); end(); }
