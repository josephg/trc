// E0080: written behind the end
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
const X: u8 = { let mut a = [1u8, 2]; unsafe { *(&mut a as *mut [u8; 2] as *mut u8).wrapping_add(2) = 1; } a[0] };
fn main() {}
