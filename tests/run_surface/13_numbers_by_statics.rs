// Constants whose value is a number that only the evaluator finds, as arguments of generic ones.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(n: i64) { if n > 9 { w(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
trait K { const N: i64; const M: i64 = Self::N + 1; }
static L: [i64; 3] = [7, 8, 9]; const S: i64 = L[2]; const F: fn(i64) = w; const G: fn(i64) = F;
struct Z; impl K for Z { const N: i64 = S; } struct Y; impl K for Y { const N: i64 = { let a = [1, 2, 3]; let mut i = 0; let mut s = 0; while i < 3 { s += a[i]; i += 1; } s }; }
fn f<T: K>() -> i64 { const { assert!(T::N > 2); T::N * 7 + T::M } }
fn main() { w(f::<Z>()); w(f::<Y>()); G(Z::M); w([1i64; S as usize][8] + S); }
