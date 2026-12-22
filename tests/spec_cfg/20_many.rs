// The same set of names in many predicates, items chosen by value.
// flags: --cfg 'level="3"' --cfg l1 --cfg l2 --cfg l3
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
macro_rules! levels { ($($n:literal)*) => { $(#[cfg(level = $n)] fn level() -> &'static str { $n })* } }
levels!("0" "1" "2" "3" "4" "5" "6");
#[cfg(all(l1, not(l2)))] const N: i64 = 1;
#[cfg(all(l2, not(l3)))] const N: i64 = 2;
#[cfg(all(l3, not(l4)))] const N: i64 = 3;
#[cfg(all(l4, not(l5)))] const N: i64 = 4;
fn main() { p(level().as_bytes()[0] as i64 - 48); p(N); }
