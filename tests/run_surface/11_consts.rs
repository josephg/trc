// Consts of many kinds, in any order.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(n: i32) { if n < 0 { unsafe { putchar(45); } w(-n); return; } if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); putchar(32); } }
fn d(n: i32) { if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); } }
const A: i32 = B + 1; const B: i32 = C.1; const C: (u8, i32) = (1, D[2]); const D: [i32; 3] = [E, E * 2, E * 3]; const E: i32 = F as i32; const F: u8 = b'a'; const G: char = 'x'; const H: bool = A > B && G == 'x'; const I: usize = "hello".len(); const J: [u8; I] = [7; I]; const KK: i32 = if H { 1 } else { 2 }; const L: i32 = match D[0] { 97 => 5, _ => 6 }; const M: i32 = { let mut s = 0; let mut i = 0; while i < 5 { s += i; i += 1; } s }; const N: u32 = !0 >> 4; const O: i64 = -5 % 3; const P: Option<i32> = Some(3); const Q: i32 = match P { Some(x) => x, None => 0 };
fn main() { w(A); w(H as i32); w(J[4] as i32); w(KK); w(L); w(M); w(N as i32); w(O as i32); w(Q); }
