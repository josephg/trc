extern "C" { fn putchar(c: i32) -> i32; }
fn out(n: i64) { if n > 9 { out(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
#[derive(Clone, Copy, PartialEq)] struct P(i64, u8); #[derive(PartialEq, Clone, Copy)] enum E { A(i64), B(u8, u8), C } struct G<T>(T); mod m { #[derive(Clone, Copy)] pub struct Q(pub i64); }
fn P2(x: (i64, u8)) -> P { P(x.0, x.1) } type F = fn(i64) -> E; const K: F = E::A; static S: F = E::A;
fn ap<T, R, Z: Fn(T) -> R>(f: Z, x: T) -> R { f(x) }
fn same(a: usize, b: usize) { out((a == b) as i64); }
fn gen<T>() -> usize { (G::<T> as fn(T) -> G<T>) as usize }
fn dbl(x: i64) -> i64 { x * 2 }
fn main() {
    same(E::A as F as usize, E::A as F as usize); same(K as usize, S as usize); same(P as fn(i64, u8) -> P as usize, P as fn(i64, u8) -> P as usize); same(gen::<i64>(), gen::<i64>()); same(gen::<i64>(), G::<i64> as fn(i64) -> G<i64> as usize);
    let v = [1i64, 2, 3]; let s: i64 = v.iter().copied().map(m::Q).map(|q| q.0).map(dbl).sum(); out(s); let o = Some(4).map(E::A); out((o == Some(E::A(4))) as i64); out(ap(P2, (3, 4)).1 as i64);
    let r: Result<P, i64> = Err(5i64).or_else(Err::<P, i64>); out(match r { Err(e) => e, Ok(p) => p.0 }); let f: [fn(u8, u8) -> E; 2] = [E::B, |a, _| E::B(a, 9)]; out(match f[1](1, 2) { E::B(a, b) => a as i64 * 10 + b as i64, E::C | E::A(_) => 0 }); let g = f[0]; out(match g(7, 8) { E::B(_, b) => b as i64, _ => 0 });
    let c = |x: i64| x + 1; let (p, q): (fn(i64) -> i64, fn(i64) -> i64) = (c, c); same(p as usize, q as usize); out(Some(Some(3)).and_then(|x| x.map(Some)).unwrap().unwrap()); let _ = (P(1, 2).1, G(1).0, E::C);
}
