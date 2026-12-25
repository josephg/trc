// A guard sees the field itself: no reference to it in a packed struct
use std::cell::Cell;
#[repr(C, packed)]
struct P(u8, Cell<u32>);
fn main() {
    match P(1, Cell::new(2)) {
        P(1, c) if c.get() == 2 => {}
        _ => {}
    }
}
