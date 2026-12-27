// A `str` or slice is no `dyn` anything: there is no room for its length.
use std::fmt::{Debug, Display};
fn takes(_: &dyn Display) {}
fn main() {
    let a: &dyn Display = "hi";
    let b: &dyn Debug = &[1u8, 2][..];
    takes("x");
    let c: Box<dyn Debug> = String::new().into_boxed_str();
    let d = "hi" as &dyn Display;
}
