// E0308
fn num(n: usize) { let _ = n; }
use std::cell::Cell; fn main() { let e = Cell::new(&[1u8, 2]); let c: Cell<&[u16]> = e; }
