pub struct S(pub i64);
impl S { pub fn get(&self) -> i64 { self.0 * 3 } }
pub static N: i64 = 100;
pub mod x;
