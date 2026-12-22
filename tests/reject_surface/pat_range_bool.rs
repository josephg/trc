enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: bool) -> i32 { match x { false..=true => 1, _ => 2 } }
fn main() {}
