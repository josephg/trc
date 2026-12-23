// The macros of core have its edition, not that of the program: `|` in a `pat`.
//@ main.rs: ; --edition 2018
fn main() { println!("{} {} {}", 'a'.is_ascii_alphabetic(), matches!(3, 1 | 3), 'x'.is_ascii_punctuation()); println!("{:?}", [1.5f64, 1e300]); }
//@ expected
true true false
[1.5, 1e300]
