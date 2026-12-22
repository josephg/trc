// Objects of supertraits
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
mod u1 { use super::*; trait A { fn a(&self) -> usize; } trait B: A {} impl A for u8 { fn a(&self) -> usize { 1 } } impl B for u8 {} pub fn main() { let x: &dyn B = &1u8; let y: &dyn A = x; num(y.a()); num(size_of_val(y)); } }
mod u2 { use super::*; trait A { fn a(&self) -> usize { 1 } } trait B { fn b(&self) -> usize { 2 } } trait C { fn c(&self) -> usize { 3 } } trait D: A + B { fn d(&self) -> usize { 4 } } trait E: C + D { fn e(&self) -> usize { 5 } } impl A for u8 {} impl B for u8 {} impl C for u8 {} impl D for u8 {} impl E for u8 {} pub fn main() { let x: &dyn E = &1u8; let c: &dyn C = x; let d: &dyn D = x; let a: &dyn A = x; let b: &dyn B = x; num(c.c()); num(d.d()); num(a.a()); num(b.b()); let b: &dyn B = d; num(b.b()); let a: &dyn A = d; num(a.a()); num(d.b()); } }
mod u3 { use super::*; trait A<T> { fn a(&self) -> usize; } trait B<T>: A<T> + A<u8> {} struct S; impl A<u8> for S { fn a(&self) -> usize { 1 } } impl A<u16> for S { fn a(&self) -> usize { 2 } } impl B<u8> for S {} impl B<u16> for S {} fn f<T>(b: &dyn B<T>) { let x: &dyn A<T> = b; let y: &dyn A<u8> = b; num(x.a()); num(y.a()); } pub fn main() { f::<u8>(&S); f::<u16>(&S); } }
mod u4 { use super::*; trait A { type T; fn a(&self) -> Self::T; } trait B: A<T = usize> {} impl A for u8 { type T = usize; fn a(&self) -> usize { 7 } } impl B for u8 {} pub fn main() { let x: &dyn B = &1u8; num(x.a()); let y: &dyn A<T = usize> = x; num(y.a()); } }
mod u5 { use super::*; trait A { type T; fn a(&self) -> Self::T; } trait B: A {} impl A for u8 { type T = usize; fn a(&self) -> usize { 7 } } impl B for u8 {} pub fn main() { let x: &dyn B<T = usize> = &1u8; let y: &dyn A<T = usize> = x; num(y.a()); } }
mod u7 { use super::*; trait A: Send { fn a(&self) -> usize; } impl A for u8 { fn a(&self) -> usize { 7 } } pub fn main() { let x: &dyn A = &1u8; let y: &dyn Send = x; num(size_of_val(y)); let z: &(dyn A + Send) = x; num(z.a()); } }
mod u8 { use super::*; trait A { fn a(&self) -> usize; } trait B: Fn(usize) -> usize + A {} impl<T: Fn(usize) -> usize> A for T { fn a(&self) -> usize { self(9) } } impl<T: Fn(usize) -> usize> B for T {} pub fn main() { let k = 2; let x: &dyn B = &|y| y * k; let y: &dyn A = x; let f: &dyn Fn(usize) -> usize = x; let g: &dyn FnOnce(usize) -> usize = x; num(y.a()); num(f(4)); num(x(5)); let h: &dyn Fn(usize) -> usize = &f; num(h(1)); } }
mod u9 { use super::*; trait A { fn a(&self) -> usize; } trait B: A {} fn up<'a, T: ?Sized + B>(t: &'a T) -> usize { t.a() } impl A for u8 { fn a(&self) -> usize { 7 } } impl B for u8 {} pub fn main() { let x: &dyn B = &1u8; num(up(x)); let p: *const dyn A = x as *const dyn B; num(unsafe { (*p).a() }); let q = x as &dyn A; num(q.a()); let m: &mut dyn B = &mut 3u8; let n: &mut dyn A = m; num(n.a()); } }
mod u11 { use super::*; trait A { fn a(&self) -> usize { 1 } } trait B { fn a(&self) -> usize { 2 } } trait C: A + B {} impl A for u8 {} impl B for u8 {} impl C for u8 {} pub fn main() { let x: &dyn C = &1u8; num(A::a(x)); num(B::a(x)); num(<dyn C as B>::a(x)); } }
mod u13 { use super::*; trait R { fn r(&self) -> usize { 9 } } trait A: R { fn a(&self) -> usize { 1 } } trait B: R { fn b(&self) -> usize { 2 } } trait C: A + B { fn c(&self) -> usize { 3 } } impl R for u8 {} impl A for u8 {} impl B for u8 {} impl C for u8 {} pub fn main() { let x: &dyn C = &1u8; let b: &dyn B = x; num(b.b()); num(b.r()); let r: &dyn R = b; num(r.r()); let r: &dyn R = x; num(r.r()); num(x.c()); num(x.r()); } }
fn main() { u1::main(); end(); u2::main(); end(); u3::main(); end(); u4::main(); end(); u5::main(); end(); u7::main(); end(); u8::main(); end(); u9::main(); end(); u11::main(); end(); u13::main(); end(); }
