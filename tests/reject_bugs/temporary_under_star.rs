// `&*X(..)` with `Deref` lasts only if `X(..)` is a constant that can be promoted.
use std::cell::Cell;
use std::ops::Deref;

struct Wrapper<T>(T);

impl<T> Deref for Wrapper<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

const WITH_CELL: Wrapper<Cell<u8>> = Wrapper(Cell::new(1));

fn a_variable(n: u8) -> &'static u8 {
    &*Wrapper(n) //~ ERROR
}

fn a_cell() -> &'static Cell<u8> {
    &*Wrapper(Cell::new(1)) //~ ERROR
}

fn a_cell_in_a_constant() -> &'static Cell<u8> {
    &*WITH_CELL //~ ERROR
}

fn something_to_drop() -> &'static String {
    &*Wrapper(String::new()) //~ ERROR
}

fn after_a_constant() -> &'static u8 {
    let _two: &'static u8 = &*Wrapper(2);
    let n = 3;
    Wrapper(n).deref() //~ ERROR
}

fn main() {}
