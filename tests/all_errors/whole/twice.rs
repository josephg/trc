struct S;
impl S { fn a() {} fn a() {} const B: u8 = 1; const B: u8 = 2; }
impl S { pub fn c(&self) -> u8 { 1 } }
impl S { fn c(&self) {} fn d(self) {} }
struct G<T>(T);
impl G<u8> { fn x() {} }
impl<T> G<T> { fn x() {} }
enum E { A = 1, B = 1, C, D = 2, F }
#[repr(u64)]
enum F { A = 18446744073709551615, B = 18446744073709551615 }
pub enum H { A = 3, B, C = 4 }
fn main() {}
