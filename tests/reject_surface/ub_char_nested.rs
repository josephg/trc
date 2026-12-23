// E0080: in an array in a tuple
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
const X: (u8, [char; 2]) = (1, ['a', unsafe { U { w: 0x110000 }.c }]);
fn main() {}
