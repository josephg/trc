struct S { x: u8 } union U { b: core::mem::ManuallyDrop<S> } fn main() {} fn f(mut u: U) { u.b.x = 1; }
