// E0616: a private field with a public method of the same name
mod a { pub struct S { x: i32 } impl S { pub fn x(&self) -> i32 { self.x } } pub fn s() -> S { S { x: 1 } } }
fn main() {
    a::s().x();
    a::s().x; //~
}
