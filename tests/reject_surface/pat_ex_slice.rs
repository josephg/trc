enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: &[bool]) -> i32 { match x { [] => 1, [true, ..] => 2, [.., false] => 3 } }
fn main() {}
