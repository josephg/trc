// Fields of variants in `offset_of!`.
#![feature(offset_of_enum)]
#![allow(dead_code, unused, incomplete_features)]
mod a {
    enum E { A(u8, u32), B { x: u16 } } pub fn main() { let o = std::mem::offset_of!(Option<u32>, Some.0); assert!(o == 4 || o == 0); std::mem::offset_of!(E, A.1); std::mem::offset_of!(E, B.x); }
}
mod b {
    use std::mem::offset_of;
    #[repr(C)] struct S { a: u8, b: (u8, u32), c: E } #[repr(u8)] #[allow(dead_code)] enum E { A(u8, u32), B { x: u16, y: u64 }, C }
    const K: usize = offset_of!(E, B.y);
    fn g<T>() -> usize { offset_of!(Option<(T, T)>, Some.0.1) }
    pub fn main() { assert!(offset_of!(E, A.0) == 1 && offset_of!(E, A.1) == 4 && offset_of!(E, B.x) == 2 && K == 8); assert!(offset_of!(S, c.B.x) == offset_of!(S, c) + 2); g::<u8>(); assert!(offset_of!(Option<&u8>, Some.0) == 0); }
}
fn main() { a::main(); b::main(); }
