// Undefined behaviour in constants: a pointer that comes from a `&` is written through.
#![allow(invalid_reference_casting)]
const CAST: () = unsafe {
    let x = 0;
    let p = &x as *const i32 as *mut i32;
    *p = 1; //~ ERROR
};
const TRANSMUTED: u8 = unsafe {
    let x = [1u8, 2];
    let p: *mut u8 = std::mem::transmute(&x);
    *p.add(1) = 3; //~ ERROR
    x[1]
};
struct S { a: u8, b: (u16, u16) }
const KEPT: u16 = unsafe {
    let s = S { a: 1, b: (2, 3) };
    let kept = (&s.b, s.a);
    let p = &raw const *kept.0 as *mut (u16, u16);
    (*p).1 = 4; //~ ERROR
    s.b.1
};
impl S { const fn place(&self) -> *mut u8 { &raw const self.a as *mut u8 } }
const OF_A_METHOD: u8 = unsafe {
    let s = S { a: 1, b: (2, 3) };
    *s.place() = 5; //~ ERROR
    s.a
};
fn main() {}
