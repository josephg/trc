// Small values with a `Drop` whose local is written in place of the copy: a panic still finds them.
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
struct D(i32);
impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct S { a: D, b: D }
fn may(n: i32) -> i32 { if std::hint::black_box(n) > 2 { resume_unwind(Box::new(n)) } n }
fn pair(n: i32) -> S { let a = D(n); let b = D(may(n + 1)); S { a, b } }
fn t(n: &str, f: impl FnOnce()) { print!("{n}: "); println!("{}", catch_unwind(AssertUnwindSafe(f)).is_ok()); }
fn main() {
    for n in 0..4 {
        t("pair", || { let s = pair(n); may(n + 2); print!("[{} {}] ", s.a.0, s.b.0); });
        t("map", || { let l = [n, n + 1, n + 2].map(|x| D(may(x))); print!("[{}] ", l[1].0); });
        t("from_fn", || { let l: [D; 3] = std::array::from_fn(|i| D(may(n + i as i32))); print!("[{}] ", l[2].0); });
        t("moved", || { let a = D(n); let b = a; may(n); let c = b; may(n + 1); let _d = (c, D(10)); may(n + 2); });
    }
}
