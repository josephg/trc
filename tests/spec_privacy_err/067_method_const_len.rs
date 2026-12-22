// E0624: a private const as the length of an array
mod a { pub struct S; impl S { const N: usize = 3; pub fn n() -> usize { S::N } } }
fn main() {
    a::S::n();
    let _x = [0u8; a::S::N]; //~
}
