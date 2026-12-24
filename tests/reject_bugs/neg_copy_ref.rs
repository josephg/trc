#![feature(negative_impls)]
struct Type;
impl !Copy for &Type {}
fn main() {}
