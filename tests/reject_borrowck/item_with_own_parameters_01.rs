// E0405
fn g() {} impl Dep for u8 { type D<K: Iterator> = std::iter::Peekable<K>; } //~ ERROR
fn main() {}
