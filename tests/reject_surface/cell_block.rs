use std::cell::Cell;
fn main() { let _ = const { &Cell::new(1) }; }
