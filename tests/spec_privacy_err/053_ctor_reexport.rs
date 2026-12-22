// E0423: a re-export of a tuple struct leaves out its private constructor
mod a {
    mod b { pub struct T(i32); impl T { pub fn new() -> T { T(1) } } }
    pub use self::b::T;
}
fn main() {
    a::T::new();
    a::T(1); //~
}
