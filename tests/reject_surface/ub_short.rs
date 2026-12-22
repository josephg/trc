// E0080: longer than what is there
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
const X: &[u8] = { let r: &[u8] = &[1, 2]; unsafe { std::slice::from_raw_parts(r.as_ptr(), 3) } };
fn main() {}
