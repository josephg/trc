pub struct S(pub i64);
impl S { pub fn get(&self) -> i64 { self.0 * 4 } }
pub static N: i64 = 1000;
