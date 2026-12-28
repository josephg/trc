use lab::*; macro_rules! add { ($v:ident, $e:expr) => { $v.push($e) }; ($v:ident) => { $v.len() } }
fn f() -> usize { let mut v = Vec::new(); add!(v, 1u8); add!(v, 2); let n = add!(v) + 1; show!(n); add!(v) }
fn main() { show!(f()); }
