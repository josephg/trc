fn f(_: fn(a: u8), g: impl Fn(a: u8)) { g(1) } //~ ERROR named parameters in parenthesized generic argument lists are experimental
fn main() { f(|_| {}, |_| {}) }
