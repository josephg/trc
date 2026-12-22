// E0616: `pub(self)` is private
mod a { pub struct S { pub(self) x: i32 } pub fn s() -> S { S { x: 1 } } }
fn main() {
    a::s().x; //~
}
