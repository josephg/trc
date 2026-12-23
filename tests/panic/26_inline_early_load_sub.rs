// flags: -O -C debug-assertions=on
// A load that is the same in every round of a loop stays behind a subtraction that overflows in the first one.
#[inline(never)]
fn f(a: u32, p: *const u32, n: usize) -> u32 { let mut s = 0; for k in 0..n { s ^= a - 1 - k as u32; s ^= unsafe { *p }; } s }
fn main() {
    let v = [1, 2, 3];
    if f(9, &v[1], 3) == 11 { f(0, 16 as *const u32, 3); }
}
