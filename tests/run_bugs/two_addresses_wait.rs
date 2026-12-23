// `&x.b` and `&y.b` wait for the call, each on a variable of its own that changes before it.
extern "C" { fn exit(c: i32) -> !; }
struct S { a: u64, b: u64 }
static G: [S; 2] = [S { a: 1, b: 2 }, S { a: 10, b: 20 }];
#[inline(never)] fn g(a: &u64, b: &u64, c: u64, d: u64) -> u64 { *a + *b * 100 + c * 10000 + d * 1000000 }
#[inline(never)] fn h(a: &u64, b: &u64, c: &u64, d: u64, e: u64, f: u64) -> u64 { *a + *b * 100 + *c * 10000 + d + e + f }
#[inline(never)] fn f1(p: u64) -> u64 { let mut x = &G[0]; let mut y = &G[0]; g(&x.b, &y.b, { x = &G[1]; 3 }, { y = &G[1]; p }) + x.a + y.a }
#[inline(never)] fn f2(p: u64) -> u64 { let mut x = &G[0]; let mut y = &G[0]; g(&x.b, &y.b, { y = &G[1]; 3 }, { x = &G[1]; p }) + x.a + y.a }
#[inline(never)] fn f3(p: u64) -> u64 { let mut x = &G[0]; let mut y = &G[1]; let mut z = &G[0]; h(&x.b, &y.b, &z.b, { y = &G[0]; p }, { z = &G[1]; p }, { x = &G[1]; p }) + x.a + y.a + z.a }
fn main() { unsafe { exit((f1(5) != 5030222) as i32 + 2 * (f2(5) != 5030222) as i32 + 4 * (f3(5) != 22038) as i32) } }
