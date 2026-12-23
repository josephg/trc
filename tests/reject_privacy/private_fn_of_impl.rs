// The impl with the visible one is not for this type.
struct Bx<T>(T); trait Num {} impl Num for u8 {} mod a { use super::*; impl<T: Num> Bx<T> { pub fn f() -> u8 { 1 } } impl Bx<String> { fn f() -> u8 { 2 } } } fn main() { println!("{}", Bx::<String>::f()); }
