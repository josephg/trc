// What a panic drops, and in which order.
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
struct D(i32);
impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct B(i32);
impl Drop for B { fn drop(&mut self) { print!("b{} ", self.0); if self.0 > 0 { resume_unwind(Box::new(self.0)); } } }
struct S { a: D, b: D, c: D }
struct T<X, Y> { x: X, y: Y }
enum E { V(D, B, D), #[allow(dead_code)] W(D), N }
fn boom() -> D { resume_unwind(Box::new(0)) }
fn may(b: bool) -> bool { std::hint::black_box(b) }
fn two(_a: D, _b: D, _c: D) { print!("two "); }
fn pars(_a: D, (_b, _): (D, D), _: D) { boom(); }
fn eat<X>(_x: X) {}
fn gen<X, Y>(x: X, y: Y, n: usize) -> (Y, X) { let v = [1, 2]; if v[n] == 1 { eat(x); boom(); loop {} } (y, x) }
fn made(_x: B) -> D { D(4) }
fn cond(n: i32) { let a = D(1); let b; if may(n > 0) { b = D(2); if may(n > 1) { eat(a); } if may(n > 2) { eat(b); } } boom(); }
fn part(n: i32) { let s = S { a: D(1), b: D(2), c: D(3) }; if may(n > 0) { eat(s.b); } if may(n > 1) { eat(s.a); } boom(); let _ = &s.c; }
fn boxed(n: i32) { let b = Box::new(S { a: D(1), b: D(2), c: D(3) }); if may(n > 0) { eat(b.b); } if n > 1 { boom(); } let _x = b.a; let _y = b.c; boom(); }
fn en(e: E, n: bool) { match e { E::V(a, _, _) if may(n) => { boom(); drop(a) } E::V(..) => { boom(); } _ => {} } }
struct C(B); impl Clone for C { fn clone(&self) -> C { if self.0.0 == -3 { boom(); } print!("c{} ", self.0.0); C(B(self.0.0 - 10)) } }
fn t(n: &str, f: impl FnOnce()) { print!("{n}: "); let r = catch_unwind(AssertUnwindSafe(f)); println!("{}", match r { Ok(()) => "ok".to_string(), Err(e) => format!("caught {:?}", e.downcast_ref::<i32>()) }); }
fn main() {
    t("args", || two(D(1), D(2), boom())); t("tuple", || { let _ = (D(1), D(2), boom()); }); t("array", || { let _ = [D(1), D(2), boom()]; }); t("struct", || { let _ = S { a: D(1), c: D(3), b: boom() }; });
    t("locals", || { let _a = D(1); let _b = B(2); let _c = D(3); }); t("params", || pars(D(1), (D(2), D(3)), D(4))); t("made", || { made(B(1)); });
    t("fields", || { let _x = T { x: T { x: B(1), y: D(2) }, y: D(3) }; }); t("last", || { let _x = (D(1), B(2)); }); t("enum", || { let _x = E::V(D(1), B(2), D(3)); let _y = E::N; });
    t("array b", || { let _x = [B(-1), B(2), B(-3), B(-4)]; }); t("vec", || { let _x = vec![B(-1), B(2), B(-3)]; }); t("box", || { let _x = Box::new(B(1)); });
    t("assign", || { let mut x = T { x: D(1), y: B(1) }; x = T { x: D(2), y: B(-2) }; let _g = D(8); x = T { x: D(3), y: B(-3) }; let _ = &x; });
    t("assign ref", || { let mut x = (D(1), B(1)); { let r = &mut x; *r = (D(2), B(-2)); } boom(); });
    t("assign field", || { let mut x = (D(1), B(1)); x.1 = B(-7); boom(); });
    for n in 0..4 { t("cond", || cond(n)); } for n in 0..3 { t("part", || part(n)); t("boxed", || boxed(n)); } for n in [true, false] { t("match", || en(E::V(D(1), B(-2), D(3)), n)); }
    for n in 0..3 { t("gen", || { let _ = gen(D(1), 5, n); }); t("gen", || { let _ = gen(7u8, D(2), n); }); }
    t("clone", || { let _x = (C(B(-1)), C(B(-2)), C(B(-3))).clone(); }); t("clone", || { let _x = [C(B(-1)), C(B(-2)), C(B(-3)), C(B(-4))].clone(); });
    t("closure", || { let (a, b) = (D(1), D(2)); let f = move || { let _x = &a; eat(b); boom(); }; f(); });
    t("loop", || { for i in 0..3 { let _d = D(i); let _e = D(i + 10); if i == 1 { boom(); } } });
    t("temp", || { let _a = D(1); two(D(2), D(3), if may(true) { let _z = D(5); boom() } else { D(4) }); });
    t("check", || { let _a = D(1); let v = [1, 2]; let i = std::hint::black_box(2); print!("{}", v[i]); });
    t("dyn", || { let _x: Box<dyn std::any::Any> = Box::new((D(1), B(2), D(3))); let _y = D(9); });
    t("inner", || { let _a = D(1); t("in", || { let _b = D(2); boom(); }); struct K; impl Drop for K { fn drop(&mut self) { t("drop", || { let _c = D(3); boom(); }); } } let _k = K; boom(); });
}
