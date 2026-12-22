// E0080: a str of bytes that are not set
union U { n: (), a: [u8; 2] }
const X: &str = unsafe { std::mem::transmute::<&[u8], &str>(&U { n: () }.a) };
fn main() {}
