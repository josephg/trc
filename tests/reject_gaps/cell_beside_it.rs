//! A variable of a constant with a cell in it, of which another field is set.
use std::cell::Cell;
const B: &(Cell<usize>, bool) = {
    let mut b = (Cell::new(0), false);
    b.1 = true;
    &{ b } //~ ERROR interior mutable shared borrows of temporaries
};
fn main() { println!("{}", B.1); }
