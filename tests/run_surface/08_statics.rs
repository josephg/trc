// Statics that refer to each other, also before they have a value.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(n: i32) { if n < 0 { unsafe { putchar(45); } w(-n); return; } if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); putchar(32); } }
fn d(n: i32) { if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); } }
struct N { v: i32, next: Option<&'static N>, me: &'static i32 }
static A: N = N { v: 1, next: Some(&B), me: &A.v }; static B: N = N { v: 2, next: Some(&C), me: &A.v }; static C: N = N { v: 3, next: Some(&A), me: &C.v };
static LATE: i32 = EARLY + B1[1]; static EARLY: i32 = 5; const B1: [i32; 2] = [ARR[2], ARR[3]]; static ARR: [i32; 4] = [1, 2, 3, 4]; static SELF: &&i32 = &&LATE; const T: &'static [i32; 4] = &ARR; static mut M: i32 = 3; static PM: usize = { let p = &raw const M; 9 };
static LEN: usize = ARR.len() + 1; static SUM: i32 = { let mut i = 0; let mut s = 0; while i < ARR.len() { s += ARR[i]; i += 1; } s };
fn main() { let mut p = &A; let mut i = 0; while i < 5 { w(p.v); p = p.next.unwrap(); i += 1; } w(*C.me); w(*B.me); w(LATE); w(**SELF); w(T[1]); w(LEN as i32); w(SUM); w(PM as i32); }
