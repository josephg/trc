// What the reader does not know is rustc's error for a program without the feature, and no gap.
const C: impl Copy = 1; //~ ERROR `impl Trait` is not allowed
fn a() { let x: impl Copy = 1; } //~ ERROR `impl Trait` is not allowed
fn b() { let f = for<'a> |x: &'a u8| -> &'a u8 { x }; } //~ ERROR binders for closures are experimental
fn c(x: u8) -> u8 { become c(x) } //~ ERROR `become` expression is experimental
fn d() { 5.match { _ => {} } } //~ ERROR postfix match is experimental
fn main() {}
