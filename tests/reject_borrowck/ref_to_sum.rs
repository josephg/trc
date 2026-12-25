// E0515
// An element of a list of constants is there for ever, but not what is computed of it.
fn f(n: i32) -> &'static i32 { &([1, 2][0] + n) } //~ ERROR
fn main() { println!("{}", f(1)); }
