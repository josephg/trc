extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
fn out(n: i64) { num(n); pc(b' '); }
struct Node { v: i64, next: &'static Node, name: &'static str } static A: Node = Node { v: 1, next: &B, name: "a" }; static B: Node = Node { v: 2, next: &C, name: "bb" }; static C: Node = Node { v: 3, next: &A, name: "ccc" };
static TAB: [i64; 5] = { let mut t = [0; 5]; let mut i = 0; while i < 5 { t[i] = (i * i) as i64 - 3; i += 1; } t };
static PT: &i64 = &TAB[3]; static SL: &[i64] = &TAB; static FS: [fn(i64) -> i64; 2] = [dbl, |x| x - 1]; fn dbl(x: i64) -> i64 { x * 2 }
static mut CNT: i64 = 10; static mut GRID: [[u16; 3]; 2] = [[1, 2, 3], [4, 5, 6]]; struct P { a: u8, b: (i32, i64) } static mut PP: P = P { a: 1, b: (2, 3) };
trait T { const N: usize; const M: i64 = Self::N as i64 * 10; } struct X; struct Y; impl T for X { const N: usize = 3; } impl T for Y { const N: usize = 4; const M: i64 = -1; }
fn prom<Q: T>() -> (&'static usize, &'static [i64; 2]) { (&Q::N, &[Q::M, 1]) }
fn blk<Q: T>() -> i64 { const { assert!(Q::N > 2); Q::N as i64 * 7 } }
fn five() -> &'static i64 { &5 } fn neg() -> &'static i64 { &-6 } fn none() -> &'static Option<i64> { &None } fn nested() -> &'static [&'static [u8]] { &[&[1, 2], b"xyz", &[]] }
const _: () = assert!(core::mem::size_of::<Node>() >= 8 + 3 * core::mem::size_of::<usize>()); const BIG: i64 = 1 << 40; const NEST: (i64, &[i64]) = (BIG / 3, &[BIG % 7, 9]);
struct D(u8); impl Drop for D { fn drop(&mut self) { pc(self.0); } } const DC: D = D(b'!'); static DS: D = D(b'?');
static mut N: i64 = 100; fn counter() -> i64 { unsafe { N += 1; N } }
fn main() {
    let mut n = &A; let mut i = 0; while i < 7 { out(n.v * 10 + n.name.len() as i64); n = n.next; i += 1; } out((A.next.next.next as *const Node == &A as *const Node) as i64); pc(b'\n');
    out(TAB[4]); out(*PT); out(SL.len() as i64 + SL[0]); out((PT as *const i64 == &TAB[3] as *const i64) as i64); out(FS[0](4) + FS[1](4)); pc(b'\n');
    unsafe { CNT += 5; CNT *= 2; out(CNT); GRID[1][2] += 60; GRID[0] = [7, 8, 9]; let g = GRID; out(g[1][2] as i64 + g[0][1] as i64); PP.b.1 -= 10; PP.a = 200; out(PP.b.1 + PP.a as i64 + PP.b.0 as i64); let r = &raw mut CNT; *r += 1; out(CNT); } pc(b'\n');
    out(*prom::<X>().0 as i64 + prom::<X>().1[0]); out(prom::<Y>().1[0]); out(blk::<X>() + blk::<Y>()); out(*five() + *neg()); out(none().is_none() as i64); out(nested()[1][2] as i64 + nested()[0].len() as i64 + nested().len() as i64);
    out(8 / const { 4 } / 2); out(const { 100 - 1 } - 1); out([const { 3 + 4 }; 2][1] * 2); out(NEST.0 + NEST.1[0]); pc(b'\n');
    { let _a = DC; DC; pc(b'.'); let _b = &DS; pc(DS.0); } out(counter() + counter()); pc(b'\n');
}
