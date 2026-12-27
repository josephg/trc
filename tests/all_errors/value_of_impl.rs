// The value of a fn that returns `impl Trait` has an error in it: what that value is has no error of its own then.
// All of these are told also when a program is made.
#![allow(dead_code)]
trait Tr {}
fn name_only() -> impl Tr {
    nothing()
}
fn by_variable() -> impl Tr {
    let value = nothing();
    value
}
fn called() -> impl Fn(u8) -> u8 {
    nothing()
}
fn before() -> impl Iterator<Item = u8> {
    let v: Vec<u8> = nothing();
    let w: i8 = "k";
    v.into_iter()
}
// Here it is known.
fn known() -> impl Tr {
    let x: u8 = "a";
    let y: u8 = "b";
    x + y
}
fn unit() -> impl Tr {
    nothing();
}
fn main() {}
