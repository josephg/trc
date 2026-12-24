// A closure that only reads a field whose place depends on the object is `Fn`; one that changes it is not.
trait B { fn boom(&self, x: u32) -> u32; fn up(&mut self); }
struct S(u32);
impl B for S { fn boom(&self, x: u32) -> u32 { self.0 + x } fn up(&mut self) { self.0 += 1; } }
struct W<T: ?Sized> { n: u8, t: T }
fn call(f: impl Fn() -> u32) -> u32 { f() + f() }
fn twice(mut f: impl FnMut() -> u32) -> u32 { f() + f() }
fn a(f: Box<W<dyn B>>) -> u32 { call(|| f.t.boom(f.n as u32)) + call(move || f.t.boom(1)) }
fn b(mut f: Box<W<dyn B>>) -> u32 { let n = twice(|| { f.t.up(); f.t.boom(0) }); n + f.t.boom(100) }
fn c(f: &mut W<dyn B>) -> u32 { let n = twice(|| { f.t.up(); f.t.boom(f.n as u32) }); let g = || f.t.boom(0); n + g() }
fn main() {
    println!("{}", a(Box::new(W { n: 1, t: S(2) })));
    println!("{}", b(Box::new(W { n: 1, t: S(2) })));
    let mut w = W { n: 7, t: S(5) };
    println!("{} {}", c(&mut w), w.t.0);
}
