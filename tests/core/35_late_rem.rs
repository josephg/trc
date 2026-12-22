// `%` whose operands turn out to be floats only after it was read.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: f64) { let mut n = (x * 1000.0) as i64; unsafe { if n < 0 { putchar(45); n = -n; } let mut k = 1000000000; while k > 0 { putchar(48 + (n / k % 10) as i32); k /= 10; } putchar(10); } }
fn ap<T: Copy, R>(x: T, y: T, f: impl Fn(T, T) -> R) -> R { f(x, y) }
struct Acc<T> { v: T }
fn main() {
    let f = |a, b| a % b; let r: f64 = f(7.5, 2.0); p(r);
    let g = |a, b| { let c = a % b; let d = c; (d, a) }; let (x, y): (f32, f32) = g(-9.75f32, 4.0); p(x as f64); p(y as f64);
    let h = |a, b| a % b; p(h(17i32, 5) as f64);
    p(ap(10.5f64, 3.0, |a, b| a % b + b % a)); p(ap(10u8, 3, |a, b| a % b) as f64);
    let mut v = Vec1::new(); let k = |s: &mut Acc<_>, x| { s.v = s.v % x; }; let mut a = Acc { v: 100.25f32 }; k(&mut a, 7.0); p(a.v as f64); v.x = 3; p(v.x as f64);
    let q = |a, b: &str| { let z = a % 1.5; (z, b.len()) }; let (m, n) = q(4.0f32, "abc"); p(m as f64); p(n as f64);
    let t = |x| (move |y| x % y); let u = t(20.5f64); p(u(6.0)); p(ap(1.0f64, 0.0, |a, b| a % b).is_nan() as u8 as f64);
}
struct Vec1 { x: i32 } impl Vec1 { fn new() -> Vec1 { Vec1 { x: 0 } } }
