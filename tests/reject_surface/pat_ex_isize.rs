enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: isize) -> i32 { match x { isize::MIN..=isize::MAX => 1 } }
fn main() {}
