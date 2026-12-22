enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: &O<V>) -> i32 { match x { O::N => 1 } }
fn main() {}
