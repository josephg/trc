use std::ops::{Deref, DerefMut};
extern "C" { fn putchar(c: i32) -> i32; }
fn o(x: u32) { fn n(x: u32) { if x > 9 { n(x / 10) } unsafe { putchar(48 + (x % 10) as i32); } } n(x); unsafe { putchar(32); } }
struct My([u32; 3], u32);
impl Deref for My { type Target = [u32; 3]; fn deref(&self) -> &[u32; 3] { o(100 + self.1); &self.0 } }
impl DerefMut for My { fn deref_mut(&mut self) -> &mut [u32; 3] { o(200 + self.1); &mut self.0 } }
fn say(x: usize) -> usize { o(x as u32 + 300); x }
struct H { b: Box<[u32; 3]>, s: &'static [u32], n: usize }
fn main() {
    let mut b = Box::new([1u32, 2, 3]); o(b[{ b[1] = 20; 1 }]); b[{ b = Box::new([4, 5, 6]); 2 }] = 60; o(b[2] + b[0]);
    let mut m = My([7, 8, 9], 1); o(m[say(1)]); m[say(2)] = 90; m[say(0)] += m.0[1]; o(m.0[0]);
    let mut h = H { b: Box::new([1, 2, 3]), s: &[1, 2, 3], n: 0 };
    o(h.b[{ h.n += 1; h.n }]); o(h.b[{ h.b = Box::new([10, 20, 30]); h.n }]); o(h.s[{ h.s = &[5, 6, 7, 8]; 3 }]);
    h.b[{ h.n += 1; h.n }] = { h.n = 0; 77 }; o(h.b[2]); o(h.n as u32);
    let mut v: Box<[Box<u32>]> = Box::new([Box::new(1), Box::new(2)]); *v[{ v[0] = Box::new(50); 0 }] += 1; o(*v[0]);
    let mut g = [[1u32, 2], [3, 4]]; let i = 0; o(g[{ g[1][0] = 9; 1 }][{ g[1][1] = 8; i }]); let x = &mut g; x[1][{ x[1] = [6, 7]; 1 }] += 1; o(g[1][1]);
}
