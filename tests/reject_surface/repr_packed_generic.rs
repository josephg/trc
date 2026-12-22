#[repr(packed)] struct S<T>(u8, T); fn f<T>(s: &S<T>) -> &T { &s.1 } fn main() { f(&S(1, 2u8)); }
