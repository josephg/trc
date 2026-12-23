// E0080: a bool that is neither, in a condition
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
const X: u8 = if unsafe { U { b: 2 }.o } { 1 } else { 2 };
fn main() {}
