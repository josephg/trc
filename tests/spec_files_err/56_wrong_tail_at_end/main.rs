// E0308: a wrong type in the last expression of a file: the place is not in the next file
mod a;
mod b;
fn main() { a::f(); }
