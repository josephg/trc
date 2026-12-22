// E0277
struct F { a: u8, t: [u8] }
fn main() { let o = std::mem::offset_of!(F, t); }
