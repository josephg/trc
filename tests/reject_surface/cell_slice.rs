use std::cell::Cell;
const B: &[Option<Cell<u8>>] = &[None, Some(Cell::new(1))];
fn main() { B.len(); }
