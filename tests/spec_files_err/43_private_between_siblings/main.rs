// E0616: a private field of a type in a sibling file
mod a;
mod b;
fn main() { b::f(a::new()); }
