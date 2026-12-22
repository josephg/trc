use std::cell::Cell;
const B: (u8, &Option<Cell<u8>>) = (1, &Some(Cell::new(1)));
fn main() { B.0; }
