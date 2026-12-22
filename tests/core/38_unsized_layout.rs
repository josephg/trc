// Layout of structs with an unsized last field: it stays last, the others are reordered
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
mod l1 { use super::*; struct F<T: ?Sized> { a: u8, b: u32, c: u16, t: T } fn s(f: &F<[u8]>) { num(f.a as usize); num(f.b as usize); num(f.c as usize); for x in &f.t { num(*x as usize); } num(size_of_val(f)); } pub fn main() { let f = F { a: 1, b: 70000, c: 3, t: [4u8, 5, 6, 7] }; s(&f); let g = F { a: 1, b: 2, c: 3, t: [9u8] }; s(&g); } }
mod l2 { use super::*; struct F<T: ?Sized> { a: u8, b: u64, c: u16, t: T } fn s(f: &mut F<[u32]>) { f.a += 1; f.c += 1; for x in &mut f.t { *x += f.c as u32; } } pub fn main() { let mut f = F { a: 1, b: 2, c: 3, t: [4u32, 5] }; s(&mut f); num(f.a as usize); num(f.b as usize); num(f.c as usize); num(f.t[0] as usize); num(f.t[1] as usize); } }
mod l3 { use super::*; use std::mem::offset_of; struct F<T: ?Sized> { a: u8, b: u32, t: T } struct G { a: u8, b: u32, c: u8 } pub fn main() { num(offset_of!(F<[u8; 4]>, a)); num(offset_of!(F<[u8; 4]>, b)); num(offset_of!(F<[u8; 4]>, t)); num(offset_of!(F<u64>, t)); num(offset_of!(G, a)); num(offset_of!(G, c)); } }
mod l4 { use super::*; use std::mem::offset_of; struct F { a: u8, b: u32, t: [u8] } pub fn main() { num(offset_of!(F, a)); num(offset_of!(F, b)); } }
mod l6 { use super::*; struct F<T: ?Sized> { a: bool, b: u32, t: T } fn w(o: Option<&F<[bool]>>) -> usize { match o { None => 0, Some(f) => f.t.len() + f.a as usize * 10 } } pub fn main() { num(w(None)); num(w(Some(&F { a: true, b: 1, t: [true, false] }))); num(size_of::<Option<F<bool>>>()); num(size_of::<Option<F<[bool; 3]>>>()); let o = Some(F { a: true, b: 1, t: true }); num(o.is_some() as usize); let n: Option<F<bool>> = None; num(n.is_none() as usize); } }
mod l7 { use super::*; use std::ptr::NonNull; struct F<T: ?Sized> { a: u16, b: u64, t: T } pub fn main() { let f = F { a: 1, b: 2, t: [1u8, 2, 3] }; let r: &F<[u8]> = &f; let n: Option<NonNull<F<[u8]>>> = Some(NonNull::from(r)); match n { Some(p) => num(unsafe { p.as_ref() }.t.len()), None => num(99) } num(size_of::<Option<NonNull<F<[u8]>>>>()); } }
mod l8 { use super::*; struct I<T: ?Sized> { x: u8, y: u32, t: T } struct F<T: ?Sized> { a: u8, b: u16, t: I<T> } pub fn main() { let f = F { a: 1, b: 2, t: I { x: 3, y: 4, t: [5u16, 6, 7] } }; let r: &F<[u16]> = &f; num(r.a as usize); num(r.b as usize); num(r.t.x as usize); num(r.t.y as usize); num(r.t.t[2] as usize); num(size_of_val(r)); num(std::mem::align_of_val(r)); num(size_of_val(&r.t)); } }
mod l9 { use super::*; struct F<T: ?Sized> { a: u8, b: u32, c: u8, t: T } static S: &F<[u16]> = &F { a: 1, b: 2, c: 3, t: [4, 5, 6] }; const C: &F<[u16]> = &F { a: 1, b: 2, c: 3, t: [4, 5] }; pub fn main() { num(S.a as usize); num(S.b as usize); num(S.t[2] as usize); num(C.c as usize); num(C.t.len()); num(size_of_val(S)); } }
mod m1 { use super::*; #[derive(PartialEq, Debug, Hash)] struct F<T: ?Sized> { a: u8, b: u32, c: u8, t: T } pub fn main() { let x = F { a: 1, b: 2, c: 3, t: [1u8, 2] }; let y = F { a: 1, b: 2, c: 3, t: [1u8, 3] }; let (p, q): (&F<[u8]>, &F<[u8]>) = (&x, &y); num((p == q) as usize); num((p == p) as usize); } }
mod m3 { use super::*; #[repr(C)] struct F<T: ?Sized> { a: u8, b: u32, c: u8, t: T } #[repr(packed)] struct P { a: u8, b: u32, t: [u8] } pub fn main() { let f = F { a: 1, b: 2, c: 3, t: [4u8, 5, 6] }; let r: &F<[u8]> = &f; num(size_of_val(r)); num(r.t[2] as usize); let b = [1u8; 12]; let p = std::ptr::slice_from_raw_parts(&b as *const u8, 3) as *const P; let q = unsafe { &*p }; num(size_of_val(q)); num(q.t[2] as usize); num(std::mem::align_of_val(q)); } }
mod m5 { use super::*; use std::mem::ManuallyDrop; #[repr(packed)] struct P<T: ?Sized> { a: u8, t: ManuallyDrop<T> } pub fn main() { let p = P { a: 1, t: ManuallyDrop::new([1u8, 2]) }; let q: &P<[u8]> = &p; num(size_of_val(q)); } }
mod m7 { use super::*; struct D(u8); #[repr(packed)] struct P { a: u8, t: [D] } pub fn main() { } }
mod m8 { use super::*; use std::mem::offset_of; struct F<T: ?Sized> { a: u8, b: u32, t: T } fn o<T: ?Sized>() -> usize { offset_of!(F<T>, a) } pub fn main() { num(o::<[u8]>()); num(o::<u64>()); num(o::<str>()); } }
fn main() { l1::main(); end(); l2::main(); end(); l3::main(); end(); l4::main(); end(); l6::main(); end(); l7::main(); end(); l8::main(); end(); l9::main(); end(); m1::main(); end(); m3::main(); end(); m5::main(); end(); m7::main(); end(); m8::main(); end(); }
