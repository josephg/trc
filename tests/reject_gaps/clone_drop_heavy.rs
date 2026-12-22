// rustc: error[E0308]: mismatched types
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
struct D(i64); impl Drop for D { fn drop(&mut self) { say(-self.0); } } impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 100) } } #[derive(Clone)] enum E { A(D), B(D, D), C } #[derive(Clone)] struct P<T> { x: T, e: E } fn d<T: Clone>(x: &T) -> T { let a = x.clone(); say(9); let b = a.clone(); say(8); b } fn main() { let p = P { x: (D(1), [D(2), D(3)]), e: E::B(D(4), D(5)) }; let q = d(&p); say(7); let r = d(&E::C); let s = P { x: q.x.0.clone(), ..q.clone() }; say(6); let t = (E::A(D(50)).clone(), 3).0; say(5); q.clone(); let _ = t.clone(); say(4); }
