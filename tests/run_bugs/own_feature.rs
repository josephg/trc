#![feature(staged_api, mine)]
#![allow(internal_features)]
#![unstable(feature = "mine", issue = "none")]
// A crate with staged_api makes its own features.
#[unstable(feature = "mine", issue = "none")]
pub fn f() -> i32 { 3 }
fn main() { println!("{}", f()); }
