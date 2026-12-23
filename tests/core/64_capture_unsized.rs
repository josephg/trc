// Closures that borrow what is behind a box or a reference and has no size.
use std::cell::Cell;
trait B { fn boom(&self, x: u32) -> u32; fn up(&mut self) {} } struct S(u32); impl B for S { fn boom(&self, x: u32) -> u32 { self.0 + x } fn up(&mut self) { self.0 += 1; } }
fn a(f: Box<dyn B>) -> u32 { let g = || { f.boom(1) }; g() + g() }
fn b(mut f: Box<dyn B>) -> u32 { let mut g = || f.up(); g(); g(); f.boom(0) }
fn c(f: &dyn B) -> u32 { let g = || f.boom(1); g() }
fn d(f: Box<dyn B>) -> u32 { let g = move || f.boom(1); g() }
fn e(f: &mut dyn B) -> u32 { let mut g = || { f.up(); f.boom(1) }; g() + g() }
fn s(f: Box<[u32]>, i: usize) -> u32 { let g = || f[i] + f.len() as u32; g() }
fn t(mut f: Box<[u32]>) -> u32 { let mut g = |i: usize| f[i] += 1; g(0); g(1); f[0] * 10 + f[1] }
fn u(f: Box<str>) -> usize { let g = || f.len(); g() }
struct W<T: ?Sized> { n: u8, t: T }
fn w(f: Box<W<[u16]>>) -> u16 { let g = || f.t[1] + f.n as u16 + f.t.len() as u16; g() }
fn x(f: &W<[u16]>) -> usize { let g = || f.t.iter().count(); g() }
fn y(f: Box<W<dyn B>>) -> u32 { let g = || f.t.boom(f.n as u32); g() }
fn z<T: ?Sized + AsRef<[u8]>>(f: Box<T>) -> usize { let g = || f.as_ref().as_ref().len(); g() }
fn deep(f: &Box<Box<dyn B>>) -> u32 { let g = || { let h = || f.boom(2); h() }; g() }
fn main() {
    println!("{} {} {} {} {}", a(Box::new(S(1))), b(Box::new(S(1))), c(&S(1)), d(Box::new(S(1))), e(&mut S(1)));
    println!("{} {} {}", s(Box::new([4, 5, 6]), 2), t(Box::new([1, 2])), u(Box::from("four")));
    println!("{} {} {}", w(Box::new(W { n: 1, t: [2, 3, 4] })), x(&W { n: 1, t: [2, 3, 4] }), y(Box::new(W { n: 7, t: S(30) })));
    println!("{} {}", z::<[u8]>(Box::new([1, 2, 3])), deep(&Box::new(Box::new(S(3)))));
    let n = Cell::new(0); let f: Box<dyn Fn(u32)> = Box::new(|x| n.set(n.get() + x)); let g = || f(3); g(); g(); println!("{}", n.get());
}
