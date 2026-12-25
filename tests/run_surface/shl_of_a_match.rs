use std::ops::{Shl, BitOr};
#[derive(Clone, Copy, PartialEq, Debug)]
struct N(i32);
impl Shl<i32> for N { type Output = i32; fn shl(self, o: i32) -> i32 { self.0 << o } }
fn main() { let i = 1i32; let m = N(3);
  let r = i | ((match m { x => x }) << i);
  println!("{r}"); }
