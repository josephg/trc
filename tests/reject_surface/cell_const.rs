use std::cell::Cell;
const A: Cell<u8> = Cell::new(1);
const B: &Cell<u8> = &A;
fn main() { B.get(); }
