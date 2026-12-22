// E0616: a private field of a const in the value of a const
mod a { pub struct S { x: i32 } impl S { pub const ONE: S = S { x: 1 }; } pub fn f() -> i32 { S::ONE.x } }
const C: i32 = a::S::ONE.x; //~
fn main() { a::f(); let _c = C; }
