mod other {
    pub use std::prelude::v1::test as skip;
}
use other as rustfmt;

mod inner {
    #[rustfmt::skip]
    pub struct Fine;
}

#[rustfmt::skip] //~ ERROR
fn table() {}

fn main() {}
