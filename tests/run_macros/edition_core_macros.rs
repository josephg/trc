// flags: --edition 2018
// The macros of core and what core does with them follow its own edition: `|` in a `pat`.
fn main() { println!("{} {} {}", 'a'.is_ascii_alphabetic(), matches!(3, 1 | 3), 'x'.is_ascii_punctuation()); dbg!(1); println!("{:?}", [1.5f64, 1e300]); }
