// References to constant expressions live forever.
extern "C" { fn putchar(c: i32) -> i32; }
fn d(n: i32) { if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); } }
fn w(n: i32) { if n < 0 { unsafe { putchar(45); } w(-n); return; } d(n); unsafe { putchar(32); } }
#[derive(Clone, Copy)] struct P { a: i32, b: (u8, i64) } struct T(i32, Option<i32>); struct L(i32); impl Drop for L { fn drop(&mut self) { w(self.0); } }
const C: i32 = 40; const A: [i32; 4] = [10, 20, 30, 40]; const PC: P = P { a: 5, b: (6, 7) };
trait K { const N: i32; } impl K for u8 { const N: i32 = 8; } impl K for u16 { const N: i32 = 16; }
fn a1() -> &'static i32 { &7 } fn a2() -> &'static [i32] { &[1, 2, 3] } fn a3() -> &'static i32 { &C } fn a4() -> &'static i32 { &(1 + 2 * C) }
fn a5() -> &'static P { &P { a: 1, b: (2, 3) } } fn a6() -> &'static T { &T(4, Some(-5)) } fn a7() -> &'static Option<i32> { &None } fn a8() -> &'static &'static i32 { &&9 }
fn a9() -> &'static i64 { &-3 } fn b1() -> &'static [&'static str] { &["ab", "cde"] } fn b2() -> &'static i32 { &A[2] } fn b3() -> &'static [i32; 4] { &A } fn b4() -> &'static i64 { &PC.b.1 }
fn b5<X: K>() -> &'static i32 { &X::N } fn b6<X: K>() -> &'static [i32] { &[X::N, 1] } fn b7() -> &'static u8 { &u8::MAX } fn b8() -> &'static bool { &(C > 3) } fn b9() -> &'static u32 { &(70000 as u32) }
fn c1() -> &'static Option<L> { &None } fn c2(b: bool) -> &'static str { let x: &'static (i32, &str) = if b { &(1, "one") } else { &(2, "three") }; x.1 } fn c3() -> &'static mut [i32] { &mut [] } fn c4() -> &'static char { &'x' }
fn c5() -> &'static [Option<P>] { &[None, Some(PC)] } fn c6() -> &'static () { &() } fn c7() -> &'static [u8; 3] { &[5; 3] }
fn stomp() -> i32 { let x = [99i32; 40]; let mut s = 0; let mut i = 0; while i < 40 { s += x[i]; i += 1; } s }
fn lo() { let l = &L(3); w(l.0); w(1); } fn lm() { let m = &mut 5; *m += 1; w(*m); let n = &mut 5; w(*n); }
fn main() {
    let (x1, x2, x3, x4, x5, x6, x7, x8, x9) = (a1(), a2(), a3(), a4(), a5(), a6(), a7(), a8(), a9()); let (y1, y2, y3, y4, y5, y6, y7, y8, y9) = (b1(), b2(), b3(), b4(), b5::<u8>(), b6::<u16>(), b7(), b8(), b9()); let (z1, z2, z3, z4, z5, z7) = (c1(), c2(true), c3(), c4(), c5(), c7());
    stomp();
    w(*x1); w(x2[0] + x2[2]); w(*x3); w(*x4); w(x5.a + x5.b.0 as i32 + x5.b.1 as i32); w(x6.0); w(x6.1.unwrap()); w(x7.is_none() as i32); w(**x8); w(*x9 as i32); w(y1[1].len() as i32); w(*y2); w(y3[3]); w(*y4 as i32); w(*y5); w(y6[0] + y6[1]); w(*y7 as i32); w(*y8 as i32); w(*y9 as i32);
    w(z1.is_none() as i32); w(z2.len() as i32); w(z3.len() as i32); w(*z4 as i32); w(z5.len() as i32); if let Some(p) = &z5[1] { w(p.a); } w(z7[2] as i32); lo(); lm(); w(cond());
}
struct Z { a: i32 }
fn cond() -> i32 { let z = 5; if &z == &5 { } match &&C { c => **c } }
