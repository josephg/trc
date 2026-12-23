// E0080: longer than anything
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
const X: &[u8] = unsafe { std::slice::from_raw_parts(&1, usize::MAX) };
fn main() {}
