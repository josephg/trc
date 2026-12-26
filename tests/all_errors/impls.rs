// What impls lack, have too much of, and have of another type.
use std::fmt::Debug;

trait Asks {
    type Small: Copy;
    type Shown: Debug;
    const SIZE: usize;
    fn takes(&self, x: u8);
    fn gives(&self);
}

struct Plain;

impl Asks for Plain {
    type Small = String;
    type Shown = Plain;
    const SIZE: usize = 1;
    fn takes(&self, x: u16) {}
    fn gives(&self) -> u8 {
        1
    }
}

impl Asks for u8 {
    type Small = u8;
    type Shown = u8;
    fn takes(&self, x: u8) {}
    fn other(&self) {}
}

trait Below: Debug + Clone {}
impl Below for Plain {}

struct Text(String);
impl Copy for Text {}

impl Debug for Vec<u8> {}

struct Twice;
impl Twice {
    fn name() {}
}
impl Twice {
    fn name() {}
}

fn main() {}
