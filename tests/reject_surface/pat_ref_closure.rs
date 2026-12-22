enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn main() { let f = |O::S(_y): O<u8>| 1; f(O::N); }
