enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: &[u8; 2]) -> i32 { match x { b"abc" => 1, _ => 2 } }
fn main() {}
