enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: (bool, bool)) -> i32 { match x { (true, _) => 1, (_, true) => 2 } }
fn main() {}
