pub const A: i64 = crate::b::B * 2;
pub const SIZE: usize = core::mem::size_of::<[u8; crate::b::LEN]>();
pub static TABLE: &[&str] = &["x", crate::b::NAME];
pub static mut COUNT: i64 = 0;
pub fn bump() { unsafe { COUNT += 1; } }
