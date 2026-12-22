struct S { a: (u8, &'static mut i32) } const A: S = S { a: (1, &mut 5) }; fn main() {}
