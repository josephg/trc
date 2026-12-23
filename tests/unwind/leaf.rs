// flags: -C panic=unwind
// Fns that call nothing but own something while a check fails.
use std::panic::{catch_unwind, AssertUnwindSafe};
struct Text { a: u64, b: u64, c: u64 }
impl Drop for Text { fn drop(&mut self) { println!("drop {} {} {}", self.a, self.b, self.c); } }
struct N(u32);
impl Drop for N { fn drop(&mut self) { println!("n {}", self.0); } }
fn t(a: u64) -> Text { Text { a, b: a + 1, c: a + 2 } }
fn ret(s: Text, p: &[u32], i: usize) -> Text { let _x = p[i]; s }
fn small(s: N, p: &[u32], i: usize) -> N { let _x = p[i]; s }
fn both(s: N, x: Text, y: N, p: &[u32], i: usize) -> (N, u32) { let _y = y; let k = p[i]; if k > 5 { return (s, k); } let _ = x; (s, 0) }
fn early(s: Text, n: usize) -> Text { for i in 0..11usize { if i > 3 { if i <= n - i { return s; } } } s }
fn sum(s: N, p: &[u32]) -> (N, u32) { let mut i = 0; let mut k = 0u32; loop { k += p[i]; i += 1; if k == 100 { return (s, k); } } }
fn over(s: N, a: i32, b: i32) -> (N, i32) { let c = a + b; let d = c * a; (s, d / b) }
fn gen<T>(s: T, p: &[u32], i: usize) -> (T, u32) { let x = p[i]; (s, x) }
fn many(a: N, b: N, c: N, d: N, e: N, f: N, g: N, h: N, j: N, i: usize) -> [N; 9] { let k = [1u8, 2]; let _z = k[i]; [a, b, c, d, e, f, g, h, j] }
fn put(p: &mut [N; 2], s: N, i: usize, z: u32) -> u32 { let r = 10 / z; p[i].0 += s.0; r }
fn go<R>(n: &str, f: impl FnOnce() -> R) { println!("{n}"); let r = catch_unwind(AssertUnwindSafe(f)); println!("{n} {}", r.is_ok()); }
fn main() {
    let p = [1, 2, 50];
    for i in [0, 3] {
        go("ret", || ret(t(1), &p, i)); go("small", || small(N(1), &p, i)); go("both", || both(N(1), t(2), N(3), &p, i));
        go("gen", || gen(N(4), &p, i)); go("gen u8", || gen(4u8, &p, i)); go("gen box", || gen(Box::new(N(5)), &p, i)); go("gen vec", || gen(vec![N(6), N(7)], &p, i));
        go("many", || many(N(1), N(2), N(3), N(4), N(5), N(6), N(7), N(8), N(9), i));
    }
    go("early", || early(t(2), 5)); go("early", || early(t(2), 9));
    go("sum", || sum(N(1), &p)); go("sum", || sum(N(1), &[50, 50]));
    go("over", || over(N(1), 2, 3)); go("over", || over(N(1), i32::MAX, 3)); go("over", || over(N(1), 0x10000, 0x10000)); go("over", || over(N(1), 2, 0));
    let mut a = [N(20), N(30)];
    go("put", || put(&mut a, N(1), 1, 5)); go("put", || put(&mut a, N(1), 2, 5)); go("put", || put(&mut a, N(1), 0, 0));
}
