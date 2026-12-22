// E0603: a field of a tuple struct that is `pub(super)`
mod a { pub mod b { pub struct T(pub(super) i32); } pub fn ok() -> b::T { b::T(1) } }
fn main() {
    a::ok();
    let _t = a::b::T(1); //~
}
