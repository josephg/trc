enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn main() { let x = O::S(1u8); let O::S(y) = x; }
