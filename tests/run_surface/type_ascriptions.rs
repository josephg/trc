#![feature(type_ascription)]
// `type_ascribe!` coerces to the type, and is a place if there is nothing to coerce.
fn main() {
    let v = type_ascribe!("5".parse().unwrap(), u8);
    let s = type_ascribe!(&[1, 2, 3], &[u64]);
    let a = [1u16, 2];
    let p = &raw const type_ascribe!(a[1], u16);
    println!("{v} {} {} {}", s.len(), p == &raw const a[1], size_of_val(&s[0]));
    let b: Box<dyn Fn(u8) -> u8> = type_ascribe!(Box::new(|x| x + 1), Box<dyn Fn(u8) -> u8>);
    println!("{}", b(1));
}
