// A const block with a cell in it is a new value each time it is borrowed.
#![allow(warnings)]
use std::cell::Cell; struct P(Cell<i32>, i32);
fn main() { for _ in 0..2 { let r = &const { Cell::new(2) }; r.set(r.get() + 1); assert!(r.get() == 3); let (a, b) = &(const { Cell::new(4) }, 5); a.set(a.get() + b); assert!(a.get() == 9); let s = &&const { Cell::new(5) }; s.set(s.get() + 1); assert!(s.get() == 6); let ref q = const { P(Cell::new(1), 2) }; q.0.set(q.0.get() + q.1); assert!(q.0.get() == 3); let z = &const { Some(3) }; assert!(z.unwrap() == 3); let ref m = &const { [Cell::new(1), Cell::new(2)] }; m[1].set(m[1].get() + 3); assert!(m[1].get() == 5); } }
