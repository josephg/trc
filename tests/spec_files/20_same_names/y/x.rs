pub struct S(pub i64);
impl S { pub fn get(&self) -> i64 { self.0 * 5 } }
pub static N: i64 = 10000;
