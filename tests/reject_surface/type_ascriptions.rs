#![feature(type_ascription)]
fn main() {
    let arr = &[1u8, 2, 3];
    let _x = type_ascribe!(arr, &[u8]); //~ ERROR mismatched types
}
