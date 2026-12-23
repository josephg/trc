// The order of the left operand of an overloaded operator and temporaries of the right one that panics.
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
fn boom(_: &D) -> D { std::panic::resume_unwind(Box::new(1)) }
fn mk(n: i32) -> D { D(n) }
impl std::ops::Add for D { type Output = D; fn add(self, _: D) -> D { D(77) } }
impl std::ops::Mul for D { type Output = D; fn mul(self, _: D) -> D { D(78) } }
impl std::ops::Neg for D { type Output = D; fn neg(self) -> D { D(-self.0) } }
impl D { fn v(self) -> bool { true } }
fn t1() -> D { let _z = D(0); D(1) + boom(&D(2)) }
fn t2() -> D { let _z = D(0); D(1) + mk(3) * boom(&D(2)) }
fn t3() -> D { let _z = D(0); D(1) * boom(&D(2)) + mk(3) }
fn t4() -> D { let _z = D(0); D(1) + mk(4) + boom(&D(2)) }
fn t5() -> D { let _z = D(0); (D(1) + boom(&D(2))) }
fn t6() -> D { let _z = D(0); ((D(1)) + (boom(&D(2)))) }
fn t7() -> D { let _z = D(0); (D(1) + boom(&D(2))) + mk(3) }
fn t8() -> D { let _z = D(0); -(D(1) + boom(&D(2))) }
fn t9() -> bool { let _z = D(0); (D(1) + boom(&D(2))).v() }
fn t10() -> D { let _z = D(0); D(1) + { let _y = D(5); D(6) + boom(&D(2)) } }
fn t11() -> D { let _z = D(0); D(1) + -boom(&D(2)) }
fn t12() -> bool { let _z = D(0); if (D(1) + boom(&D(2))).v() { true } else { false } }
fn t13() -> D { let _z = D(0); return D(1) + boom(&D(2)); }
fn t14() -> (D, D) { let _z = D(0); (D(3), D(1) + boom(&D(2))) }
fn main() {
    let t = |n: &str, f: &mut dyn FnMut()| { print!("{n}: "); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err(); println!("{r}"); };
    macro_rules! all { ($($n:ident)*) => { $( t(stringify!($n), &mut || { $n(); }); )* } } all!(t1 t2 t3 t4 t5 t6 t7 t8 t9 t10 t11 t12 t13 t14);
    t("c1", &mut || { let f = || D(1) + boom(&D(2)); f(); }); t("c2", &mut || { let f = |a: D| a + boom(&D(2)); f(D(1)); });
}
