extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct S; struct D; impl Drop for D { fn drop(&mut self) { p(9); } } enum E { V } struct G<T>(T); mod m { pub struct U; } fn f() -> S { p(1); S } const C: S = S;
fn main() { let mut a = 0; S = S; (S, a) = (S, 1); p(a); S = f(); E::V = E::V; let e; (E::V, e) = (E::V, 2); p(e); [S, S] = [S, f()]; G(m::U) = G(m::U); G::<S>(S) = G(S); (S, _) = (C, 1); D = D; p(3); (D, a) = (D, 5); p(a); let x = 5; let y; (y) = x; p(y); }
