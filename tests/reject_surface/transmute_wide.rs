// ERROR: cannot transmute between types of different sizes
struct S<T> { data: T }
fn foo<T>(a: &S<T>) -> &[T] { unsafe { std::mem::transmute(a) } }
fn main() { foo(&S { data: 1u8 }); }
