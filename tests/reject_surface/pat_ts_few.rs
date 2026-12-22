struct S(u8, u8);
enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: S) -> i32 { match x { S(1) => 1, _ => 2 } }
fn main() {}
