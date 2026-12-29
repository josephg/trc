fn f() -> [u8; { let x: u8 = 300 - 45; x as usize }] { [0; 255] }
struct S<const N: usize>;
impl<const N: usize> S<N> { const A: [u8; N - 5] = [0; N - 5]; }
fn main() { println!("{}", f().len()); }
