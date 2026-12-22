// E0451: a field that is `pub(super)`
mod a { pub mod b { pub struct S { pub(super) x: i32 } } pub fn ok() -> b::S { b::S { x: 1 } } }
fn main() {
    a::ok();
    let _s = a::b::S { x: 1 }; //~
}
