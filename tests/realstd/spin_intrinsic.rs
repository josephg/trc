// A loop that waits for another thread loads each time, also if the intrinsic is right in it. It ends, or hangs.
#![feature(core_intrinsics)]
#![allow(internal_features)]
use std::intrinsics::{atomic_load, AtomicOrdering::*};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
static A: AtomicU32 = AtomicU32::new(0);
static B: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
#[inline(never)] fn acquire() { while unsafe { atomic_load::<u32, { Acquire }, false>(A.as_ptr()) } != 2 {} }
#[inline(never)] fn relaxed(k: usize) { while unsafe { atomic_load::<usize, { Relaxed }, false>(B[k].as_ptr()) } == 0 {} }
#[inline(never)] fn seq() -> u32 { let mut n = 0; loop { let x = unsafe { atomic_load::<u32, { SeqCst }, false>(A.as_ptr()) }; n |= x; if x > 7 { return n & 8; } } }
fn go<T: Send + 'static>(f: fn() -> T, set: fn()) -> T { let t = std::thread::spawn(f); std::thread::sleep(std::time::Duration::from_millis(20)); set(); t.join().unwrap() }
fn main() {
    go(acquire, || A.store(2, Ordering::Release)); println!("acquire");
    go(|| relaxed(1), || B[1].store(1, Ordering::Relaxed)); println!("relaxed");
    println!("seq {}", go(seq, || A.store(8, Ordering::SeqCst)));
}
