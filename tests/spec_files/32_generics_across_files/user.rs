use crate::{iter::*, list::List};
struct Loud(i64);
impl Drop for Loud { fn drop(&mut self) { crate::p(self.0); } }
pub fn sum() -> i64 { let l = fold(Count { at: 0, to: 10 }, List::new(0i64), |mut l, x| { l.set(l.get() + x); l }); l.get() * 100 + l.n as i64 }
pub fn closures(k: i64) -> i64 { let f = move |x: i64| x * k; f(3) + fold(Count { at: 0, to: 3 }, 0, |a, x| a + f(x)) }
pub fn drops() { let _a = Loud(1); let _b = (Loud(2), Loud(3)); }
