// E0404: the bound names a struct
struct S;
fn f<T: S>(t: T) {}
fn main() {}
