// E0277
fn num(n: usize) { let _ = n; }
use std::cell::Cell; trait A {} fn main() { let c: Cell<&dyn A> = Cell::new(&5u8); }
