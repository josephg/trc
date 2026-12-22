pub struct S(pub i64);
impl S { pub fn get(&self) -> i64 { self.0 * 2 } }
pub static N: i64 = 10;
pub mod x;
