enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: &[u8; 1]) -> i32 { match x { b"a" => 1 } }
fn main() {}
