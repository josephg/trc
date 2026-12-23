// Methods with the ABI of C, called by way of a vtable.
use std::pin::Pin;
#[repr(C)] #[derive(Clone, Copy)] struct Big { a: u64, b: u64, c: u64 }
#[repr(C)] #[derive(Clone, Copy)] struct Two { a: f64, b: f64 }
trait F {
    extern "C" fn plain(&self);
    extern "C" fn args(&self, a: u8, b: f64, c: Two, d: Big, e: i8) -> f64;
    extern "C" fn big(&mut self, a: u64) -> Big;
    extern "C" fn two(&self, a: f64) -> Two;
    extern "C" fn small(&self, a: i32) -> i8;
    extern "C" fn take(self: Box<Self>, a: u32) -> u32;
    extern "C" fn pinned(self: Pin<&mut Self>, a: u32) -> Big;
}
struct S(u32);
impl Drop for S { fn drop(&mut self) { println!("drop {}", self.0); } }
impl F for S {
    extern "C" fn plain(&self) { println!("plain {}", self.0); }
    extern "C" fn args(&self, a: u8, b: f64, c: Two, d: Big, e: i8) -> f64 { self.0 as f64 + a as f64 + b + c.a * c.b + (d.a + d.b + d.c) as f64 + e as f64 }
    extern "C" fn big(&mut self, a: u64) -> Big { self.0 += 1; Big { a, b: self.0 as u64, c: a * 2 } }
    extern "C" fn two(&self, a: f64) -> Two { Two { a, b: self.0 as f64 } }
    extern "C" fn small(&self, a: i32) -> i8 { (a + self.0 as i32) as i8 }
    extern "C" fn take(self: Box<Self>, a: u32) -> u32 { println!("take {a}"); self.0 + a }
    extern "C" fn pinned(self: Pin<&mut Self>, a: u32) -> Big { Big { a: a as u64, b: self.0 as u64, c: 0 } }
}
fn all<T: F + ?Sized>(f: &mut T) -> f64 { f.plain(); f.big(3).b as f64 + f.two(0.5).a }
fn main() {
    let mut f: Box<dyn F> = Box::new(S(5));
    f.plain();
    println!("{}", f.args(1, 0.5, Two { a: 2.0, b: 3.0 }, Big { a: 1, b: 2, c: 3 }, -4));
    let b = f.big(9);
    println!("{} {} {}", b.a, b.b, b.c);
    println!("{} {}", f.two(1.5).a, f.two(1.5).b);
    println!("{}", f.small(-20));
    println!("{} {}", all(&mut *f), all(&mut S(1)));
    println!("{}", unsafe { Pin::new_unchecked(&mut *f) }.pinned(8).b);
    println!("{}", f.take(100));
    println!("{}", Box::new(S(70)).take(1));
}
