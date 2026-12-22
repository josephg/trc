// E0080: in a constant with parameters
use std::mem::transmute; #[derive(Clone, Copy)] union U { n: (), b: u8, w: u32, o: bool, c: char, r: &'static u8, z: usize, s: &'static [u8], p: [usize; 2], t: &'static str } #[repr(u8)] #[derive(Clone, Copy)] enum E { A = 1, B = 5 }
struct G<T>(T); impl<T> G<T> { const X: bool = unsafe { U { b: 4 }.o }; } const Y: bool = G::<u8>::X;
fn main() {}
