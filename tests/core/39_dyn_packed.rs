// Packed structs that end in an object; types of arguments that are only known later in the arguments of `dyn`.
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
mod k1 { use super::*; #[repr(C, packed(2))] struct P<T: ?Sized>(u8, std::mem::ManuallyDrop<T>); trait A { fn f(&self) -> usize; } impl A for u64 { fn f(&self) -> usize { 7 } } impl A for u8 { fn f(&self) -> usize { *self as usize } } fn off<T: ?Sized>(p: &P<T>) -> usize { unsafe { std::ptr::addr_of!(p.1) as *const u8 as usize - std::ptr::addr_of!(p.0) as usize } } pub fn main() { let a = P(1, std::mem::ManuallyDrop::new(5u64)); let p: &P<dyn A> = &a; num(size_of_val(p)); num(std::mem::align_of_val(p)); num(off(p)); let b = P(1, std::mem::ManuallyDrop::new(9u8)); let q: &P<dyn A> = &b; num(size_of_val(q)); num(std::mem::align_of_val(q)); num(off(q)); num(off(&a)); num(off(&b)); } }
mod k2 { use super::*; #[repr(C, packed)] struct P<T: ?Sized>(u8, std::mem::ManuallyDrop<T>); const fn md<T>(t: T) -> std::mem::ManuallyDrop<T> { std::mem::ManuallyDrop::new(t) } #[repr(C)] struct Q<T: ?Sized>(u8, T); trait A { } impl A for u64 {} impl A for u16 {} pub fn main() { let a = Q(1, P(2, md(Q(1, 5u64)))); let p: &Q<P<Q<dyn A>>> = &a; num(size_of_val(p)); num(std::mem::align_of_val(p)); num(size_of_val(&a)); let a = Q(1u8, P(2, md(5u16))); let p: &Q<P<dyn A>> = &a; num(size_of_val(p)); num(size_of_val(&a)); let a = Q(1u8, Q(2, 5u16)); let p: &Q<Q<dyn A>> = &a; num(size_of_val(p)); num(size_of_val(&a)); let a = Q(1u8, Q(2, Q(3, 5u64))); let p: &Q<Q<Q<dyn A>>> = &a; num(size_of_val(p)); num(size_of_val(&a)); num(size_of_val(&p.1.1)); } }
mod k3 { use super::*; #[derive(Clone, Copy)] struct C(u32); #[derive(Clone, Copy)] struct G<T>(T); pub fn main() { let a: &dyn Fn(_) -> C = &C; num(a(1).0 as usize); let b: &dyn Fn(_) -> G<u32> = &G; num(b(2).0 as usize); let mut c: &mut dyn FnMut(_, u8) = &mut |x: usize, y| num(x + y as usize); c(3, 1); } }
mod k4 { use super::*; trait S1<T> { type X; fn a(&self) -> T; } trait S2<T, U>: S1<U> { fn b(&self) -> T; } struct Z; impl S1<u8> for Z { type X = usize; fn a(&self) -> u8 { 3 } } impl S2<usize, u8> for Z { fn b(&self) -> usize { 4 } } pub fn main() { let z: &dyn S2<_, u8, X = usize> = &Z; let k: usize = z.b(); num(k); num(z.a() as usize); } }
fn main() { k1::main(); end(); k2::main(); end(); k3::main(); end(); k4::main(); end(); }
