// error: UnwindSafe
use std::{cell::Cell, panic::catch_unwind, rc::Rc};
fn main() { let c = Rc::new(Cell::new(1)); let _ = catch_unwind(move || c.set(2)); }
