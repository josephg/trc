use std::panic::AssertUnwindSafe; use std::cell::Cell;
fn once<R>(f: impl FnOnce() -> R) -> R { f() } fn boxed(f: Box<dyn FnOnce() -> D>) -> D { f() } fn two<F: FnOnce() -> u8>(f: F) -> (u8, u8) { (f(), 1) }
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn main() { let c = Cell::new(1); let d = D(1);
 println!("{}", once(AssertUnwindSafe(|| { let _d = d; c.set(5); c.get() }))); let e = D(2); let s = D(9);
 println!("{}", boxed(Box::new(AssertUnwindSafe(move || { let _e = &e; let _ = s; D(8) }))).0); println!("{:?}", two(AssertUnwindSafe(|| 7)));
 let f = D(3); let _g = AssertUnwindSafe(move || f.0); println!("end"); let h: Box<dyn FnOnce() -> D> = Box::new(AssertUnwindSafe(|| D(4))); drop(h); }
