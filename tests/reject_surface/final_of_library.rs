#![feature(final_associated_functions, share_trait)]
use std::clone::Share;
struct S;
impl Clone for S { fn clone(&self) -> S { S } }
impl Share for S {
    fn share(&self) -> S { S } //~ ERROR cannot override `share`
}
fn main() {}
