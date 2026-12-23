// E0080: behind a reference
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
const X: &(u8, bool) = &(1, unsafe { U { b: 7 }.o });
fn main() {}
