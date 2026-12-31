#![allow(warnings)]
pub struct F { s: Box<[u32]>, pub cols: usize }
impl std::ops::Index<usize> for F { type Output = [u32]; fn index(&self, i: usize) -> &[u32] { &self.s[i..] } }
impl std::ops::IndexMut<usize> for F { fn index_mut(&mut self, i: usize) -> &mut [u32] { &mut self.s[i..] } }
pub struct V { d: *mut u32, s: usize } pub struct W { d: *mut [u32], s: usize }
pub fn a(m: &mut F, x: usize) -> V { V { d: &mut m[x][x], s: m.cols } }
pub fn b(m: &mut F, x: usize) -> W { W { d: &mut m[x], s: m.cols } }
pub fn c(m: &mut F, x: usize) -> usize { let d: *mut u32 = &mut m[x][x]; m.cols }
pub fn d(m: &mut F, x: usize) -> (*mut u32, usize) { (&mut m[x][x], m.cols) }
pub fn e(m: &mut F, x: usize) -> (*mut u32, usize) { (&mut m[x][x] as *mut u32, m.cols) }
pub fn f(m: &mut F, x: usize) -> V { V { d: &mut m.s[x], s: m.cols } }
pub fn g(mut m: F, x: usize) -> V { V { d: &mut m[x][x], s: m.cols } }
pub fn h(m: &mut F, x: usize) -> (&mut u32, usize) { (&mut m[x][x], m.cols) }
fn main() {}
