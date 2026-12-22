extern "C" { fn putchar(c: i32) -> i32; } struct S { P1000000000: u8, U1000000000000: u32 } fn P1000000000x() -> u8 { 65 }
fn main() { let P1000000000 = 66; let r = { let U1000000000000 = 67; P1000000000 }; let s = S { P1000000000: 68, U1000000000000: 69 }; unsafe { putchar(r); putchar(s.P1000000000 as i32); putchar(s.U1000000000000 as i32); } }
