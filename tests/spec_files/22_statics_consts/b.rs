pub const B: i64 = LEN as i64 * 10;
pub const LEN: usize = 3;
pub const NAME: &str = "four";
pub static ARR: [i64; LEN] = [1, 2, crate::a::A];
pub struct S { pub f: i64 }
pub static S: S = S { f: B + 1 };
pub fn bump() { unsafe { super::a::COUNT += 10; } }
