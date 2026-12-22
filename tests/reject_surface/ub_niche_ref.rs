// E0080: the reference in an Option is not from anywhere
const X: Option<&u8> = unsafe { std::mem::transmute(16usize) };
fn main() {}
