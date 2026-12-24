#![deny(unused_import_braces, non_ascii_idents, break_with_label_and_loop, ambiguous_negative_literals, non_shorthand_field_patterns)]
use std::fmt::{Debug}; //~ ERROR braces around Debug is unnecessary
use std::{fmt::{self}, cmp::Ordering};
struct P { x: u8, y: u8 }
fn show(d: &dyn Debug) -> Ordering { println!("{d:?}"); fmt::Error.cmp(&fmt::Error) }
fn main() {
    let größe = 1; //~ ERROR identifier contains non-ASCII characters
    show(&größe);
    let x = 'a: loop { break 'a { 3 }; }; //~ ERROR this labeled break expression is easy to confuse
    let y = 'a: loop { break 'a ({ 3 }); };
    show(&-1i32.abs()); //~ ERROR `-` has lower precedence than method calls
    show(&(x -1i32.abs() + y));
    let P { x: x, y: other } = P { x: 1, y: 2 }; //~ ERROR the `x:` in this pattern is redundant
    show(&(x, other));
}
