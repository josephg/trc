// `static mut`, whole and in parts.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(n: i32) { if n < 0 { unsafe { putchar(45); } w(-n); return; } if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); putchar(32); } }
fn d(n: i32) { if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); } }
static mut N: i32 = 3; static mut A: [i32; 4] = [1, 2, 3, 4]; struct P { a: i32, b: (u8, i32) } static mut Q: P = P { a: 1, b: (2, 3) };
fn inc() -> i32 { unsafe { N += 1; N } }
fn main() { w(inc()); w(inc()); unsafe { A[2] = 9; A[1] += 5; w(A[1] + A[2]); Q.b.1 = 7; Q.a += Q.b.1; w(Q.a); let p = &raw mut N; *p = 100; w(N); let i = 3; A[i] = 5; w(A[i]); let r = &raw const Q; w((*r).a); } }
