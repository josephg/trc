enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn main() { let f = |x: E| match x { E::A => 1, E::B(_) => 2 }; f(E::A); }
