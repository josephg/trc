// edition: 2024
// Operands that are constants with a destructor, left by break.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
struct Print(usize);
impl Drop for Print { fn drop(&mut self) { println!("{}", self.0); FOO[self.0].store(true, Ordering::Relaxed); assert_eq!(BAR.fetch_sub(1, Ordering::Relaxed), self.0); } }
const A: Print = Print(0);
const B: Print = Print(1);
static FOO: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];
static BAR: AtomicUsize = AtomicUsize::new(2);
fn main() { loop { std::mem::forget(({ A }, B, Print(2), break)); } println!("{:?}", FOO); }
