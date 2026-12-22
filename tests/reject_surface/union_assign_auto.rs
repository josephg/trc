struct S { x: u8 } union U { b: &'static mut S } fn main() {} fn f(u: U) { u.b.x = 1; }
