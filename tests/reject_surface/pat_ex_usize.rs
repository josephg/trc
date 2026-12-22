enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: usize) -> i32 { match x { 0..=0xffff_ffff_ffff_ffff => 1 } }
fn main() {}
