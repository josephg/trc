#![feature(type_ascription)]
// `type_ascribe!` tells the type of an expression. Nothing is coerced, so a place stays a place.
fn main() {
    let v = type_ascribe!("5".parse().unwrap(), u8);
    let mut a = [1u16, 2];
    let p = &raw const type_ascribe!(a[1], u16);
    println!("{v} {}", p == &raw const a[1]);
    type_ascribe!(a, [u16; 2])[0] = 7;
    println!("{a:?} {}", size_of_val(&type_ascribe!([1, 2, 3], [u64; 3])));
}
