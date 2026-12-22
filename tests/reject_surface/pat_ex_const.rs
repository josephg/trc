const K: u8 = 3;
enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: u8) -> i32 { match x { 0..K => 1, K => 2, 5.. => 3 } }
fn main() {}
