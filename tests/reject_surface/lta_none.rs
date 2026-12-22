// E0107
fn f<T>(t: T) {} fn main() { f::<'static, u8>(1); }
