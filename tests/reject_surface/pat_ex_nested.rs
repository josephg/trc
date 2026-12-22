enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: O<O<bool>>) -> i32 { match x { O::N => 1, O::S(O::N) => 2, O::S(O::S(true)) => 3 } }
fn main() {}
