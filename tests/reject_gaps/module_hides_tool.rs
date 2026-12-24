mod rustfmt {
    pub fn skip() {}
}

mod inner {
    #[rustfmt::skip]
    pub struct Fine;
}

fn first() {}

#[rustfmt::skip] //~ ERROR
struct Table;

fn main() {}
