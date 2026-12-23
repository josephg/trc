// flags: -C panic=unwind
// A temporary of a `let` panics when it is dropped: the others go first, then the variables.
use std::panic::{catch_unwind, AssertUnwindSafe};
struct D(i32);
impl Drop for D { fn drop(&mut self) { println!("{}", self.0); if self.0 < 0 { panic!("{}", self.0); } } }
struct P { a: D, b: D }
fn two(a: i32, b: i32) -> P { P { a: D(a), b: D(b) } }
fn pass(d: D, _: &D, _: &D, _: &D) -> D { d }
fn main() {
    for k in 0..5 { println!("- {k}"); let s = |i: i32| if i == k { -i - 10 } else { i + 10 };
        let _ = catch_unwind(AssertUnwindSafe(|| { let v = pass(D(1), &D(s(1)), &D(s(2)), &D(s(3))); println!("v {}", v.0); }));
        let _ = catch_unwind(AssertUnwindSafe(|| { let P { a, b: _b } = P { a: pass(D(2), &D(s(1)), &D(s(2)), &D(s(3))), b: D(3) }; println!("a {}", a.0); }));
        let _ = catch_unwind(AssertUnwindSafe(|| { let v = (two(4, s(1)).a, two(5, s(2)).a, two(6, s(3)).a); println!("v {}", v.0.0); }));
        let _ = catch_unwind(AssertUnwindSafe(|| { let v = &two(7, 8); let w = pass(D(9), &v.b, &D(s(1)), &D(s(2))); println!("w {}", w.0); }));
    }
}
