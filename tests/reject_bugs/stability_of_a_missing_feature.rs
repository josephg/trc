#![feature(staged_api)]
#![allow(internal_features)]
#![unstable(feature = "own", issue = "none")]
#[unstable(feature = "first", issue = "none", implied_by = "nowhere")] //~ ERROR
pub fn first() {}
#[stable(feature = "second", since = "1.0.0")]
pub fn second() {}
struct A(Missing); //~ ERROR
fn main() {}
