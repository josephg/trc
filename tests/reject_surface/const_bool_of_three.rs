const fn b(p: *const bool) -> u32 { unsafe { *p as u32 } }
const _: () = { let v = 3_u8; b(&v as *const u8 as *const bool); }; //~ ERROR
fn main() {}
