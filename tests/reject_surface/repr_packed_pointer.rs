#[repr(C, packed)] struct S<T>(u8, *const T);
fn f<T>(s: &S<T>) { let _x = &s.1; } //~ ERROR reference to field of packed struct is unaligned
fn main() { f(&S(1, &2u8)); }
