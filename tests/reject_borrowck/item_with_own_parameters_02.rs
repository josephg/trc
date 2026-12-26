// E0405
fn h() {} impl Dep for u8 { type D<K: Iterator> = Vec<K::Item>; } //~ ERROR
fn main() {}
