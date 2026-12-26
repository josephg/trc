// E0405
fn j() {} impl<T: 'static> Dep for Vec<T> { type D<K: Iterator> = (&'static T, K::Item); } //~ ERROR
fn main() {}
