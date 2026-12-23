// E0080: of no value
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
enum V {} union W { n: (), v: std::mem::ManuallyDrop<V> } const X: std::mem::ManuallyDrop<V> = unsafe { W { n: () }.v };
fn main() {}
