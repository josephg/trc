enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: (O<bool>, bool)) -> i32 { match x { (O::S(true) | O::N, _) => 1, (O::S(false), true) => 2 } }
fn main() {}
