// E0425: an unknown name in the third file; the lines before it differ in number from file to file
mod a;
mod b;
fn main() { a::f(); b::f(); }
