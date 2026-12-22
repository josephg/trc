const K: u16 = 1;
enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: u8) -> i32 { match x { K => 1, _ => 2 } }
fn main() {}
