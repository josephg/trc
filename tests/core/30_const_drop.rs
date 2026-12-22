// A const that needs drop, borrowed: every use is a value of its own, dropped as a whole.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i32) { unsafe { putchar(48 + x / 10); putchar(48 + x % 10); putchar(10); } }
struct D(i32); impl Drop for D { fn drop(&mut self) { p(self.0); } }
struct T { a: D, b: Option<D>, n: i32 } const C: T = T { a: D(1), b: Some(D(2)), n: 3 }; const O: Option<D> = None; const L: [D; 2] = [D(4), D(5)];
impl T { fn set(&mut self) { self.b = None; p(40); } }
fn main() { { let r = &C.a; p(r.0 + 20); } { let r = &mut C.b; p(21); *r = None; p(22); } p(C.n); p(30); C.set(); p(31); { let r = &L[1]; p(r.0); p(32); } { let r = &mut O; *r = Some(D(9)); p(33); } O.replace(D(8)); p(34); let x = C.a; p(35); }
