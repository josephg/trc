// What a trait with objects may have; inherent impls, coercions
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
mod os13 { use super::*; trait A { fn f<T>(&self, t: T) where Self: Sized; fn n() where Self: Sized; fn s(self) -> Self where Self: Sized; } fn g(a: &dyn A) {} pub fn main() {} }
mod os14 { use super::*; trait A { fn f(self); } fn g(a: &dyn A) {} pub fn main() {} }
mod os15 { use super::*; trait A { fn f(self: &Self) -> usize; fn h(self: &mut Self) {} } impl A for u8 { fn f(&self) -> usize { 3 } } pub fn main() { let a: &dyn A = &1u8; num(a.f()); } }
mod os18 { use super::*; trait A { type T; fn f(&self, o: Self::T); } impl A for u8 { type T = usize; fn f(&self, o: usize) { num(o) } } pub fn main() { let a: &dyn A<T = usize> = &1u8; a.f(5); } }
mod os21 { use super::*; trait A { type T; } trait B: A<T = u8> {} fn g(a: &dyn B) {} pub fn main() {} }
mod os22 { use super::*; trait A { type T where Self: Sized; } fn g(a: &dyn A) {} pub fn main() {} }
mod os26 { use super::*; trait A { fn f<'a>(&'a self, o: &'a u8) -> &'a u8; } fn g(a: &dyn A) {} pub fn main() {} }
mod os28 { use super::*; trait A { fn f(&self) where Self: Copy; } fn g(a: &dyn A) {} pub fn main() {} }
mod inh { use super::*; trait A { fn f(&self) -> usize; } impl dyn A { fn twice(&self) -> usize { self.f() * 2 } fn mk() -> usize { 9 } } impl A for u8 { fn f(&self) -> usize { *self as usize } } pub fn main() { let a: &dyn A = &4u8; num(a.twice()); num(<dyn A>::mk()); } }
mod inh2 { use super::*; trait A { fn f(&self) -> usize; } impl dyn A + Send { fn twice(&self) -> usize { self.f() * 2 } } impl A for u8 { fn f(&self) -> usize { *self as usize } } pub fn main() { let a: &(dyn A + Send) = &4u8; num(a.twice()); } }
mod timp { use super::*; trait A { fn f(&self) -> usize; } trait B { fn g(&self) -> usize; } impl B for dyn A { fn g(&self) -> usize { self.f() + 1 } } impl A for u8 { fn f(&self) -> usize { *self as usize } } fn p<T: B + ?Sized>(t: &T) -> usize { t.g() } pub fn main() { let a: &dyn A = &4u8; num(a.g()); num(p(a)); } }
mod timp4 { use super::*; trait A { fn f(&self) -> usize; } trait B { fn g(&self) -> usize; } impl<T: ?Sized + A> B for T { fn g(&self) -> usize { self.f() + 1 } } impl A for u8 { fn f(&self) -> usize { 6 } } pub fn main() { let a: &dyn A = &4u8; num(a.g()); } }
mod timp5 { use super::*; trait A { fn f(&self) -> usize; } impl<T: ?Sized + A> A for &T { fn f(&self) -> usize { (**self).f() + 1 } } impl A for u8 { fn f(&self) -> usize { 6 } } pub fn main() { let a: &dyn A = &4u8; let b: &dyn A = &a; num(b.f()); num((&&&a).f()); } }
mod hid { use super::*; trait A { fn f(&self) -> usize; } impl A for u8 { fn f(&self) -> usize { 6 } } fn mk() -> impl A { 5u8 } pub fn main() { let x = mk(); let a: &dyn A = &x; num(a.f()); num(size_of_val(a)); } }
mod hid2 { use super::*; fn mk(k: usize) -> impl Fn(usize) -> usize { move |x| x + k } pub fn main() { let x = mk(3); let a: &dyn Fn(usize) -> usize = &x; num(a(4)); } }
mod cast { use super::*; trait A { fn f(&self) -> usize; } impl A for u8 { fn f(&self) -> usize { *self as usize } } pub fn main() { let x = 9u8; let p = &x as *const u8 as *const dyn A; num(unsafe { (*p).f() }); let q: *const dyn A = &x; let r = q as *const u8; num(unsafe { *r } as usize); num((q as *const () as usize == &x as *const u8 as usize) as usize); } }
mod self1 { use super::*; trait A { fn f(&self) -> usize; fn me(&self) -> &dyn A where Self: Sized { self } } impl A for u8 { fn f(&self) -> usize { *self as usize } } pub fn main() { num(5u8.me().f()); } }
mod arr { use super::*; trait A { fn f(&self) -> usize; } impl A for u8 { fn f(&self) -> usize { *self as usize } } impl A for u16 { fn f(&self) -> usize { *self as usize } } pub fn main() { let l: &[&dyn A] = &[&1u8, &2u16]; for x in l { num(x.f()); } let t: (&dyn A, u8) = (&3u8, 1); num(t.0.f()); let v = [&1u8 as &dyn A, &2u16]; num(v[1].f()); } }
mod cond { use super::*; trait A { fn f(&self) -> usize; } impl A for u8 { fn f(&self) -> usize { *self as usize } } impl A for u16 { fn f(&self) -> usize { *self as usize } } pub fn main() { for i in 0..3 { let a: &dyn A = if i == 0 { &1u8 } else { &2u16 }; num(a.f()); let b: &dyn A = match i { 0 => &1u8, 1 => &7u16, _ => a }; num(b.f()); } } }
mod retd { use super::*; trait A { fn f(&self) -> usize; } impl A for u8 { fn f(&self) -> usize { *self as usize } } struct S { a: u8 } impl S { fn g(&self) -> &dyn A { &self.a } fn h(&self) -> Option<&dyn A> { Some(&self.a) } } pub fn main() { let s = S { a: 8 }; num(s.g().f()); num(s.h().unwrap().f()); } }
mod stat { use super::*; trait A: Sync { fn f(&self) -> usize; } impl A for u8 { fn f(&self) -> usize { *self as usize } } static X: &dyn A = &5u8; static T: [&dyn A; 2] = [&1u8, &2u8]; const C: &dyn A = &6u8; pub fn main() { num(X.f()); num(T[1].f()); num(C.f()); } }
mod ov2 { use super::*; trait A {} trait B {} impl<T: A> B for T {} impl B for dyn A {} pub fn main() {} }
mod ov3 { use super::*; trait A {} trait B {} impl B for dyn A {} impl B for dyn A + Send {} pub fn main() {} }
mod ob8 { use super::*; trait A {} impl A for u8 {} pub fn main() { let x: &(dyn A + Send) = &1u8; let y: &dyn A = x; let z: &dyn Send = x; } }
mod ob19 { use super::*; trait A {} type D = dyn A; impl A for u8 {} pub fn main() { let x: &D = &1u8; let y: &(dyn A) = x; } }
mod ob26 { use super::*; trait A { fn f(self); fn g(&self) -> usize { 4 } } impl A for u8 { fn f(self) {} } pub fn main() { let x: &dyn A = &1u8; num(x.g()); } }
mod unsafe1 { use super::*; trait A { unsafe fn f(&self) -> usize; } impl A for u8 { unsafe fn f(&self) -> usize { 5 } } pub fn main() { let x: &dyn A = &1u8; num(unsafe { x.f() }); } }
mod prec2 { use super::*; trait A {} fn f(x: &(dyn A + Send), y: &(dyn A)) {} fn g<'a>(x: &'a (dyn A + 'a + Sync)) {} pub fn main() {} }
mod hrtb { use super::*; trait A<'a> { fn a(&self, x: &'a u8) -> &'a u8; } impl<'a> A<'a> for u8 { fn a(&self, x: &'a u8) -> &'a u8 { x } } fn f(d: &dyn for<'a> A<'a>) -> usize { let y = 3u8; *d.a(&y) as usize } pub fn main() { num(f(&1u8)); } }
mod ov7 { use super::*; trait B {} impl<T> B for T {} impl B for str {} impl B for [u8] {} pub fn main() {} }
fn main() { os13::main(); end(); os14::main(); end(); os15::main(); end(); os18::main(); end(); os21::main(); end(); os22::main(); end(); os26::main(); end(); os28::main(); end(); inh::main(); end(); inh2::main(); end(); timp::main(); end(); timp4::main(); end(); timp5::main(); end(); hid::main(); end(); hid2::main(); end(); cast::main(); end(); self1::main(); end(); arr::main(); end(); cond::main(); end(); retd::main(); end(); stat::main(); end(); ov2::main(); end(); ov3::main(); end(); ob8::main(); end(); ob19::main(); end(); ob26::main(); end(); unsafe1::main(); end(); prec2::main(); end(); hrtb::main(); end();  ov7::main(); end(); }
