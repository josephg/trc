// && and || in constants: what is not evaluated leaves nothing behind.
extern "C" { fn putchar(c: i32) -> i32; }
const A: f64 = 1.0; const Z: i32 = 0;
const C: [bool; 10] = [((A != 1.0) || true) || true, false && (A < 2.0 && A > 0.5), (A < 2.0 || A > 3.0) && true, true || 1 / Z == 1, false && (1 / Z == 1 || A > 0.5), (A == 1.0 && Z == 0) || Z == 1, ((A < 1.0) || false) && true, !(A < 1.0 && true), false || (A < 2.0 && true), (true && A != 1.0) | (Z == 0 && A == 1.0)];
const K: i32 = if 0 == 0 || 1 / Z == 1 { 5 } else { 6 }; static S: i8 = if 1u8 != 1 && (1.0 > 2.0 && (2.0 > 4.0)) { 1 } else { 2 }; static T: i8 = if ((1.0 != 1.0) || true) || true { 1 } else { 2 };
fn main() { let mut i = 0; while i < 10 { unsafe { putchar(48 + C[i] as i32); } i += 1; } unsafe { putchar(48 + K); putchar(48 + S as i32); putchar(48 + T as i32); putchar(10); } }
