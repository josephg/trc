// flags: -O -C debug-assertions=on
// A load that is the same in every round of a loop stays behind the check that panics in the first one.
#[inline(never)]
fn f(v: &[u32], p: *const u32, n: usize) -> u32 { let mut s = 0; for k in 0..n { s ^= v[k]; s ^= unsafe { *p }; } s }
fn main() {
    let v = [1, 2, 3];
    if f(&v, &v[1], 3) == 2 { f(&v[..0], 16 as *const u32, 3); }
}
