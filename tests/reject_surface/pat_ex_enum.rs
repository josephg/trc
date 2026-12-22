enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: E) -> i32 { match x { E::A => 1, E::C { .. } => 2 } }
fn main() {}
