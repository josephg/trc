// E0616: a private array behind an index
mod a { pub struct S { x: [i32; 3] } pub fn s() -> S { S { x: [1, 2, 3] } } }
fn main() {
    let s = a::s();
    let _y = s.x[1]; //~
}
