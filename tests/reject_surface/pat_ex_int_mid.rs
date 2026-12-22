enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: i32) -> i32 { match x { i32::MIN..=-1 => 1, 1.. => 2 } }
fn main() {}
