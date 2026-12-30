pub const A: *const u8 = unsafe { (&0u8 as *const u8).offset(-1) }; //~ ERROR
fn main() {}
