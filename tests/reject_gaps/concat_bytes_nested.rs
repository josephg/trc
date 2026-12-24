#![feature(concat_bytes)]
fn main() {
    concat_bytes!([1, b"a"]); //~ ERROR cannot concatenate doubly nested array
}
