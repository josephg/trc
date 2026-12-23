// `let` with a pattern that is no name, of a value that is 16 bytes: the place that `match` and `if` fill must have its size, or they write over a temporary.
struct D(u64, u64);
impl Drop for D { fn drop(&mut self) { assert!(self.0 == 7 && self.1 == 8); } }
impl D { fn n(&self) -> Option<i32> { Some(self.0 as i32) } }
fn f() { let _ = match D(7, 8).n() { Some(v) if v > 5 => 7u128 ^ 5u128, _ => 5u128 }; }
fn g(k: i128) { let (0.. | ..0) = (if D(7, 8).n().is_some() { k } else { -k }); }
fn h(k: i32) { let _ = if D(7, 8).n().is_some() { if k > 1 { [1u64, 2, 3, 4] } else { [2; 4] } } else { [5u64; 4] }; }
fn i() -> u128 { let x @ _ = match D(7, 8).n() { Some(v) => v as u128 + (1 << 70), _ => 5u128 }; x }
fn main() { f(); g(-1); h(2); assert!(i() == (1 << 70) + 7); }
