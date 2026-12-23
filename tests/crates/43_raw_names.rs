//! In the pattern of a macro `r#a` is another name than `a`, also across crates.
//@ lib.rs
#[macro_export] macro_rules! which { (a $($x:tt)*) => { 1 }; (r#a) => { 2 }; ($(a),* ; r#b) => { 3 }; ($(r#a),* ; b) => { 4 }; ($($x:tt)*) => { 0 } }
#[macro_export] macro_rules! call { ($($x:tt)*) => { $crate::which!($($x)*) } }
//@ main.rs: lib
use lib::*;
macro_rules! mine { (r#struct) => { "raw" }; (struct) => { "word" }; ($x:ident) => { "name" } }
fn main() {
    println!("{} {} {} {} {}", which!(a), which!(r#a), which!(a b), which!(; r#b), which!(; b)); println!("{} {} {} {}", which!(r#a, r#a; b), which!(r#a, a; b), call!(r#a), call!(a));
    println!("{} {} {}", mine!(r#struct), mine!(struct), mine!(r#fn)); let r#fn = 3; println!("{} {}", r#fn, stringify!(r#fn a));
}
//@ expected
1 2 1 3 4
4 0 2 1
raw word name
3 r#fn a
