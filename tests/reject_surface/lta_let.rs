// E0107
struct S<'a> { a: &'a u8 } fn main() { let _: S<'static, 'static> = S { a: &1 }; }
