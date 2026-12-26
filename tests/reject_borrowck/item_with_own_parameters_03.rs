// E0405
fn i() {} impl Dep for u8 { type D<K: Iterator> = &'static K::Item; } //~ ERROR
fn main() {}
