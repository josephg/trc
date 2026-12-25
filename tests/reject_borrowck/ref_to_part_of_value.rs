// E0515
// An element of what is made here is not there for ever, as one of a constant is.
const K: i32 = 5;
fn f() -> &'static i32 { match vec![1, K][1] { ref x => x } } //~ ERROR
fn main() { println!("{}", f()); }
