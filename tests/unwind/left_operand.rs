// The left operand of an operator that is a method is dropped if the right one panics or leaves.
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct P { a: D, b: D } impl Drop for P { fn drop(&mut self) { print!("P "); } }
fn boom() -> D { std::panic::resume_unwind(Box::new(1)) }
fn mk(n: i32) -> D { D(n) }
fn p() -> P { P { a: D(1), b: D(2) } }
impl std::ops::Add for D { type Output = D; fn add(self, _: D) -> D { D(77) } }
impl std::ops::Add<D> for P { type Output = P; fn add(self, _: D) -> P { self } }
impl std::ops::AddAssign for D { fn add_assign(&mut self, _: D) { } }
impl std::ops::Index<D> for P { type Output = i32; fn index(&self, _: D) -> &i32 { &1 } }
impl std::ops::Neg for D { type Output = D; fn neg(self) -> D { D(-self.0) } }
impl PartialEq for D { fn eq(&self, _: &D) -> bool { true } }
struct F(D); impl std::ops::Shl<i32> for F { type Output = D; fn shl(self, _: i32) -> D { D(3) } }
fn no() -> i32 { panic!() }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let t = |n: &str, f: &mut dyn FnMut()| { print!("{n}: "); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err(); println!("{r}"); };
    t("temp", &mut || { let _x = D(1) + boom(); });
    t("call", &mut || { let _x = mk(1) + boom(); });
    t("var", &mut || { let a = D(1); let _x = a + boom(); });
    t("big", &mut || { let _x = p() + boom(); });
    t("bigvar", &mut || { let a = p(); let _x = a + boom(); });
    t("chain", &mut || { let _x = mk(1) + mk(2) + boom(); });
    t("nest", &mut || { let _x = mk(1) + (mk(2) + boom()); });
    t("assign", &mut || { let mut a = D(1); a += boom(); });
    t("index", &mut || { let _x = p()[boom()]; });
    t("neg", &mut || { let _x = -mk(5) + boom(); });
    t("eq", &mut || { let _x = mk(1) == boom(); });
    t("shl", &mut || { let _x = F(D(4)) << no(); });
    t("ret", &mut || { let f = || -> D { D(1) + { return D(8); } }; f(); });
    t("brk", &mut || { loop { let _x = D(1) + { if no as usize != 0 { break } mk(2) }; } });
    t("generic", &mut || { fn g<T: std::ops::Add<U>, U>(t: T, f: fn() -> U) { let _x = t + f(); } g(D(1), boom); g(p(), boom); });
}
