// rustc: error[E0284]: type annotations needed
fn d<T>() -> T { loop {} } fn main() { if false { let y = 1u8 + d(); } }
