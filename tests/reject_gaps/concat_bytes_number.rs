#![feature(concat_bytes)]
fn main() {
    concat_bytes!(b"a", 300); //~ ERROR cannot concatenate numeric literals
}
