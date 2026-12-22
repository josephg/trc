// Names in predicates are not keywords of the language: names of attributes, types, variables; `all`, `any` and `not` as plain names.
// flags: --cfg all --cfg 'not="x"' --cfg i32 --cfg main --cfg cfg --cfg union
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn main() { p(cfg!(all) as i64); p(cfg!(any) as i64); p(cfg!(not = "x") as i64); p(cfg!(all(all, not(any))) as i64); p(cfg!(i32) as i64); p(cfg!(main) as i64); p(cfg!(cfg) as i64); p(cfg!(union) as i64); #[cfg(any(any))] p(100); #[cfg(not(not = "y"))] p(5); }
