// dyn Fn, FnMut and FnOnce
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
mod fn1 { use super::*; pub fn main() { let k = 3; let f: &dyn Fn(usize) -> usize = &|x| x + k; num(f(4)); num((*f)(5)); } }
mod fn2 { use super::*; fn dbl(x: usize) -> usize { x * 2 } pub fn main() { let k = 3; let c = |x: usize| x + k; let p: fn(usize) -> usize = dbl; let l: [&dyn Fn(usize) -> usize; 6] = [&c, &dbl, &p, &|x| x, &&c, &&&p]; for f in l { num(f(7)); end(); } } }
mod fnmut { use super::*; fn go(f: &mut dyn FnMut(usize)) { f(1); f(2); } pub fn main() { let mut s = 0; go(&mut |x| s += x); num(s); go(&mut |x| num(x)); let mut g = |x: usize| num(x + 1); go(&mut g); go(&mut &mut g); } }
mod gen { use super::*; fn app<F: Fn(usize) -> usize>(f: F) -> usize { f(3) } pub fn main() { let k = 9; let f: &dyn Fn(usize) -> usize = &|x| x * k; num(app(f)); num(app(&f)); num(app(&&f)); } }
mod wide { use super::*; fn app<F: ?Sized + Fn(usize) -> usize>(f: &F) -> usize { f(3) + (*f)(4) } pub fn main() { let k = 9; let f: &dyn Fn(usize) -> usize = &|x| x * k; num(app(f)); num(app(&f)); num(app(&|x| x)); } }
mod widemut { use super::*; fn app<F: ?Sized + FnMut(usize)>(f: &mut F) { f(3); f(4) } pub fn main() { let mut k = 9; { let f: &mut dyn FnMut(usize) = &mut |x| k += x; app(f); app(&mut *f); app(&mut |x| num(x)); } num(k); } }
mod strct { use super::*; struct S<'a> { f: &'a dyn Fn(&str) -> usize, n: usize } impl<'a> S<'a> { fn go(&self) -> usize { (self.f)("abc") + self.n } } pub fn main() { let s = S { f: &|x| x.len(), n: 1 }; num(s.go()); } }
mod big { use super::*; pub fn main() { let b = [1usize, 2, 3]; let f: &dyn Fn([usize; 3], &str, u8) -> [usize; 3] = &|a, s, c| [a[0] + b[0], a[1] + s.len(), a[2] + c as usize]; let r = f([10, 20, 30], "four", 5); num(r[0]); num(r[1]); num(r[2]); fn g(a: [usize; 3], _: &str, _: u8) -> [usize; 3] { a } let h: &dyn Fn([usize; 3], &str, u8) -> [usize; 3] = &g; num(h([7, 8, 9], "", 0)[2]); } }
mod fat { use super::*; pub fn main() { let f: &dyn Fn(&str) -> &str = &|s| s; num(f("hello").len()); fn id(s: &str) -> &str { s } let g: &dyn Fn(&str) -> &str = &id; num(g("hi").len()); } }
mod hr { use super::*; fn go(f: &dyn for<'a> Fn(&'a [usize]) -> &'a usize) { num(*f(&[4, 5])); } pub fn main() { go(&|x| &x[1]); } }
mod unit { use super::*; pub fn main() { let f: &dyn Fn() = &|| num(1); f(); f(); let g: &(dyn Fn() + Send + Sync) = &|| num(2); g(); let h: &dyn Fn() = g; h(); } }
mod sup { use super::*; trait Cb: Fn(usize) -> usize { fn name(&self) -> usize { 7 } } impl<T: Fn(usize) -> usize> Cb for T {} pub fn main() { let k = 1; let c: &dyn Cb = &move |x| x + k; num(c(4)); num(c.name()); } }
mod sup2 { use super::*; trait N { fn n(&self) -> usize; } trait Cb: N + Fn(usize) -> usize { fn name(&self) -> usize { self(1) } } impl<T: Fn(usize) -> usize> N for T { fn n(&self) -> usize { 5 } } impl<T: Fn(usize) -> usize> Cb for T {} pub fn main() { let k = 1; let c: &dyn Cb = &move |x| x + k; num(c(4)); num(c.name()); num(c.n()); } }
mod ops { use super::*; fn mk<'a>(l: &[&'a dyn Fn(usize) -> usize], x: usize) -> usize { let mut x = x; for f in l { x = f(x); } x } pub fn main() { let a = 2; num(mk(&[&|x| x + a, &|x| x * a, &|x| x - 1], 5)); } }
mod drops { use super::*; struct D(usize); impl Drop for D { fn drop(&mut self) { num(self.0); } } pub fn main() { let d = D(5); let c = move |x: usize| { let _y = &d; num(x); }; let f: &dyn Fn(usize) = &c; f(1); f(2); } }
mod ret { use super::*; pub fn main() { let k = 5; let f: &dyn Fn(bool) -> Option<usize> = &|b| if b { Some(k) } else { None }; num(f(true).unwrap_or(1)); num(f(false).unwrap_or(1)); } }
mod float { use super::*; pub fn main() { let k = 5.0; let f: &dyn Fn(f64, f32) -> f64 = &|a, b| a * k + b as f64; num(f(2.0, 1.5) as usize); fn g(a: f64, b: f32) -> f64 { a } let h: &dyn Fn(f64, f32) -> f64 = &g; num(h(8.0, 1.0) as usize); } }
mod map { use super::*; pub fn main() { let k = 2; let f: &dyn Fn(usize) -> usize = &|x| x * k; let mut s = 0; for x in [1usize, 2, 3].iter().map(|x| f(*x)) { s += x; } num(s); num(Some(4).map(f).unwrap_or(0)); } }
fn main() { fn1::main(); end(); fn2::main(); end(); fnmut::main(); end(); gen::main(); end(); wide::main(); end(); widemut::main(); end(); strct::main(); end(); big::main(); end(); fat::main(); end(); hr::main(); end(); unit::main(); end(); sup::main(); end(); sup2::main(); end(); ops::main(); end(); drops::main(); end(); ret::main(); end(); float::main(); end(); map::main(); end(); }
