//! Whether a program tracks moves is found by the names in it: here only a library has one of them.
//@ lib.rs
use std::task::{Context, Waker, RawWaker, RawWakerVTable};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
pub static N: AtomicU32 = AtomicU32::new(0);
static V: RawWakerVTable = RawWakerVTable::new(|p| { N.fetch_add(1, Relaxed); RawWaker::new(p, &V) }, |_| {}, |_| {}, |_| { N.fetch_add(100, Relaxed); });
pub fn make() -> Waker { unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &V)) } }
pub fn with(f: fn(&mut Context<'_>)) { let w = make(); f(&mut Context::from_waker(&w)) }
//@ none.rs
pub fn twice(x: u32) -> u32 { x * 2 }
//@ mid.rs: lib none
pub fn n() -> u32 { none::twice(lib::N.load(std::sync::atomic::Ordering::Relaxed)) }
//@ main.rs: lib mid none
struct D; impl Drop for D { fn drop(&mut self) { println!("own"); } }
fn main() { let a = lib::make(); println!("{}", mid::n()); drop(a); println!("{}", mid::n()); lib::with(|_| {}); let _d = D; println!("{}", none::twice(mid::n())); }
//@ expected
0
200
800
own
