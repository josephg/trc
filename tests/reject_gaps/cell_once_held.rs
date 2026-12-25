//! What a variable of a constant ever held counts, not what it holds at the end.
use std::cell::Cell;
const A: &Option<Cell<usize>> = {
    let mut a = Some(Cell::new(0));
    a = None;
    &{ a } //~ ERROR interior mutable shared borrows of temporaries
};
const C: &Option<Cell<usize>> = {
    let c: Option<Cell<usize>> = None;
    &{ c }
};
fn main() { println!("{} {}", A.is_none(), C.is_none()); }
