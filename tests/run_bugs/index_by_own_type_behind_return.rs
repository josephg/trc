// Indexing by a type of its own behind an early return: what is borrowed is borrowed behind the label.
use std::ops::{Index, IndexMut}; use std::cell::Cell;
#[derive(Clone, Copy)] struct P(u32);
impl<T> Index<P> for [T] { type Output = T; fn index(&self, p: P) -> &T { &self[p.0 as usize] } }
impl<T> IndexMut<P> for [T] { fn index_mut(&mut self, p: P) -> &mut T { &mut self[p.0 as usize] } }
struct S { which: Box<[bool]>, len: usize }
impl S { fn ins(&mut self, pid: P) -> Result<bool, u8> { if self.which[pid] { return Ok(false); } self.len += 1; self.which[pid] = true; Ok(true) } }
struct Ins { a: u32 } struct I { ins: Vec<Ins>, k: usize }
fn main() { let mut s = S { which: vec![false; 3].into(), len: 0 }; println!("{:?} {:?} {}", s.ins(P(1)), s.ins(P(1)), s.len); }
impl S { fn try_ins(&mut self, p: P) -> Result<bool, u8> { if p.0 as usize > self.which.len() { return Err(7); } if self.which[p] { return Ok(false); } Ok(true) } }
