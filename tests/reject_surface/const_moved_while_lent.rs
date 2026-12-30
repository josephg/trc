pub enum V { U8(u8), S(String) }
const fn moved() -> V { let mut l = V::U8(0); let _r = &mut l; std::mem::forget(l); V::U8(1) } //~ ERROR destructor of `V`
const fn given() -> V { let mut l = V::U8(0); let _r = &mut l; l } //~ ERROR destructor of `V`
fn main() {}
