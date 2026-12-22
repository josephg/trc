// The same for one field, with and without `mut`.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i32) { unsafe { putchar(48 + x / 10); putchar(48 + x % 10); putchar(10); } }
struct D(i32); impl Drop for D { fn drop(&mut self) { p(self.0); } }
struct T { a: D, b: Option<D>, n: i32 } const C: T = T { a: D(1), b: Some(D(2)), n: 3 }; const O: Option<D> = None; const L: [D; 2] = [D(4), D(5)];
fn mk() -> T { T { a: D(1), b: Some(D(2)), n: 3 } }
fn main() { { let r = &mut C.b; p(21); } { let r = &mut mk().b; p(22); } { let r = &C.b; p(23); } { let r = &mut mk().a; p(24); } { let r = &mut C.a; p(25); } }
