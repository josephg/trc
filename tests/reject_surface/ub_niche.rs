// E0080: a niche that says no variant
const X: Option<bool> = unsafe { std::mem::transmute(9u8) };
fn main() {}
