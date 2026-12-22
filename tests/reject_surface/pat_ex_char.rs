enum E { A, B(u8), C { x: bool } }
enum O<T> { S(T), N }
enum V {}
struct D(u8);
fn f(x: char) -> i32 { match x { '\0'..='\u{d7fe}' => 1, '\u{e000}'.. => 2 } }
fn main() {}
