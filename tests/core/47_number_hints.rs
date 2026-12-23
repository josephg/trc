// The expected result of a call says what type a number without one is, before a closure sees it.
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
mod q1 { use super::*; fn f(v: &[u8]) -> usize { let extra = if v.is_empty() { 0 } else { 1 }; v.iter().fold(extra, |acc, &b| acc.wrapping_add({ if b < 128 { 0 } else { 1 } })) } pub fn main() { num(f(&[1, 200])); } }
mod q2 { use super::*; fn f(v: &[u8]) -> u64 { let e = 1; let n: u64 = v.iter().fold(e, |a, b| a.max(*b as u64)); n } pub fn main() { num(f(&[1, 200]) as usize); } }
mod q3 { use super::*; struct S; impl S { fn a<B>(&self, b: B) -> B { b } fn t<B, F: Fn(B) -> B>(&self, b: B, f: F) -> B { f(b) } } pub fn main() { let e = 200; let x: u8 = S.t(e, |x| x.wrapping_add(100)); num(x as usize); let b: bool = S.a(3) == 3; num(b as usize); let y: u32 = S.a(1) << S.a(2u8); num(y as usize); let z: u64 = S.a(1) + S.a(2); num(z as usize); } }
mod q4 { use super::*; struct S; impl S { fn a<B: Copy>(&self, b: B) -> B { b } } pub fn main() { let i: i64 = S.a(1) as i64; num(i as usize); let u: usize = [1usize, 2][S.a(1)]; num(u); let f: f32 = S.a(1.5); num(f as usize); let s: u8 = S.a(1u8); num(s as usize); } }
mod q5 { use super::*; fn t<B, F: Fn(B) -> B>(b: B, f: F) -> B { f(b) } pub fn main() { let e = 200; let x: u8 = t(e, |x| x.wrapping_add(100)); num(x as usize); let w: u16 = t(3, |x| x + 1) << 1u8; num(w as usize); } }
fn main() { q1::main(); end(); q2::main(); end(); q3::main(); end(); q4::main(); end(); q5::main(); end(); }
