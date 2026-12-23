// `&o[0].0` is what `o` points to: the variable itself, which changes before the call.
extern "C" { fn exit(c: i32) -> !; }
#[inline(never)] fn g(a: &u64, b: u64) -> u64 { *a + b }
static G: [(u64, u64); 4] = [(1, 2), (3, 4), (5, 6), (7, 8)];
fn f1() -> u64 { let mut o: &[(u64, u64)] = &G; g(&o[0].0, { o = &G[2..]; o[0].1 }) }
fn f2() -> u64 { let mut o: &[(u64, u64)] = &G; g(&o[0].1, { o = &G[2..]; o[0].1 }) }
fn f3(i: usize) -> u64 { let mut o: &[(u64, u64)] = &G; g(&o[1].0, { o = &G[i..]; o[0].1 }) }
fn f4(mut o: &(u64, u64)) -> u64 { g(&o.0, { o = &G[2]; o.1 }) }
fn f5(mut o: &u64) -> u64 { g(&*o, { o = &G[2].0; 0 }) + *o }
fn main() { unsafe { exit(!(f1() == 7 && f2() == 8 && f3(2) == 9 && f4(&G[0]) == 7 && f5(&G[0].0) == 6) as i32) } }
