pub const K: i32 = 10;
#[macro_use] mod n;
pub mod l;
pub fn deep() -> i32 { twice!(l::L) }
