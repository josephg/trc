// E0080: in a ManuallyDrop a reference may dangle, but not be null
const X: std::mem::ManuallyDrop<&u8> = unsafe { std::mem::transmute(0usize) };
fn main() {}
