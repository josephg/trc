use std::cell::Cell;
const P: *mut u32 = Cell::new(42).as_ptr(); //~ ERROR
fn main() {}
