struct S { a: u8, b: u8 }
enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: S) -> i32 { match x { S { .., a: 1 } => 1, _ => 2 } }
fn main() {}
