// The same as discriminants.
enum E { A = { const fn f(x: isize) -> isize { x + 1 } f(4) }, B, C = { let x = 9; x * 2 }, D = { struct S { a: isize } let s = S { a: 40 }; s.a } } fn main() { println!("{} {} {} {}", E::A as i32, E::B as i32, E::C as u8, E::D as i64); }
