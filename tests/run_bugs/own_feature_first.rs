// `staged_api` may stand behind the features that it allows a crate to make.
#![feature(mine, staged_api)]
#![allow(internal_features)]
#![unstable(feature = "mine", issue = "none")]

#[unstable(feature = "mine", issue = "none")]
pub fn f() -> i32 {
    3
}
fn main() {
    println!("{}", f());
}
