// flags: -O
// Of two checks that are the same in each round, the first one that fails is the one that is seen, behind what the first round does before.
extern "C" { fn putchar(c: i32) -> i32; }
#[inline(never)] fn f(n: usize, a: u32, b: u32, v: &[u32], i: usize) -> u32 { let (mut k, mut s) = (0, 0); while k < n { s ^= a * b; s ^= v[i]; k += 1; } s }
#[inline(never)] fn g(n: usize, a: u32, b: u32) { let mut k = 0; while k < n { unsafe { putchar(65 + k as i32); } let x = a - b; unsafe { putchar(48 + x as i32); } k += 1; } unsafe { putchar(10); } }
fn main() { if f(0, 1 << 20, 1 << 20, &[], 4) == 0 && f(2, 2, 3, &[1], 0) == 0 { g(2, 5, 3); g(0, 3, 5); g(2, 3, 5); } }
