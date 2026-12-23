// If an operand panics: those before it and its temporaries, in closures and conditions the last one first (their scope is that of the expression), else operands first.
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct S { a: D, b: D } enum E { A(D, D), B }
fn boom(_: &D) -> D { std::panic::resume_unwind(Box::new(1)) }
fn mk(n: i32) -> D { D(n) }
fn two(_a: D, _b: D) -> bool { true }
fn two2(_a: D, _b: D) -> D { D(50) }
fn idg<T>(x: T, _b: D) -> T { x }
impl D { fn m(self, _: D) -> bool { true } fn r(&self, _: D) -> bool { true } fn me(self) -> D { D(self.0 + 100) } }
impl std::ops::Add for D { type Output = D; fn add(self, _: D) -> D { D(77) } }
fn main() {
    let t = |n: &str, f: &mut dyn FnMut()| { print!("{n}: "); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err(); println!("{r}"); };
    let c = || true;
    t("closure", &mut || { let f = || two(D(1), boom(&D(2))); f(); });
    t("cond", &mut || { if two(D(1), boom(&D(2))) { print!("x"); } });
    t("while", &mut || { while two(D(1), boom(&D(2))) { print!("x"); } });
    t("and", &mut || { let _ = c() && two(D(1), boom(&D(2))); });
    t("or", &mut || { let _ = !c() || two(D(1), boom(&D(2))); });
    t("andif", &mut || { if c() && two(D(1), boom(&D(2))) { print!("x"); } });
    t("andifl", &mut || { if two(D(1), boom(&D(2))) && c() { print!("x"); } });
    t("guard", &mut || { match 1 { 1 if two(D(1), boom(&D(2))) => {} _ => {} } });
    t("arm", &mut || { match 1 { 1 => two(D(1), boom(&D(2))), _ => false }; });
    t("then", &mut || { let _y = if c() { two(D(1), boom(&D(2))) } else { true }; });
    t("scrut", &mut || { match two(D(1), boom(&D(2))) { _ => {} } });
    t("method", &mut || { let f = || { let _z = D(0); D(1).m(boom(&D(2))) }; f(); });
    t("method2", &mut || { let f = || { let _z = D(0); mk(1).me().m(boom(&D(2))) }; f(); });
    t("methodr", &mut || { let f = || { let _z = D(0); D(1).r(boom(&D(2))) }; f(); });
    t("recv", &mut || { let f = || { let _z = D(0); two2(D(1), boom(&D(2))).me() }; f(); });
    t("struct", &mut || { let f = || { let _z = D(0); S { a: D(1), b: boom(&D(2)) } }; f(); });
    t("structb", &mut || { let f = || { let _z = D(0); S { b: D(1), a: boom(&D(2)) } }; f(); });
    t("variant", &mut || { let f = || { let _z = D(0); E::A(D(1), boom(&D(2))) }; f(); });
    t("array", &mut || { let f = || { let _z = D(0); [D(1), mk(3), boom(&D(2))] }; f(); });
    t("tup", &mut || { let f = || { let _z = D(0); (D(1), (D(3), boom(&D(2)))) }; f(); });
    t("tup2", &mut || { let f = || { let _z = D(0); (D(1), two2(D(4), D(5)).r(mk(7)), (D(3), boom(&D(2)))) }; f(); });
    t("paren", &mut || { let f = || { let _z = D(0); (two(D(1), boom(&D(2)))) }; f(); });
    t("not", &mut || { let f = || { let _z = D(0); !two(D(1), boom(&D(2))) }; f(); });
    t("eq", &mut || { let f = || { let _z = D(0); true == two(D(1), boom(&D(2))) }; f(); });
    t("turbo", &mut || { let f = || { let _z = D(0); idg::<D>(D(1), boom(&D(2))) }; f(); });
    t("ref", &mut || { let f = || { let _z = D(0); two(D(1), boom(&D(2))) as i32 }; f(); });
    t("inner", &mut || { let f = || { let _z = D(0); two(D(1), { let _y = D(4); two2(D(5), boom(&D(2))) }) }; f(); });
    t("vec", &mut || { let f = || { let _z = D(0); vec![D(1), boom(&D(2))] }; f(); });
    t("mixed", &mut || { let f = || { let _z = D(0); two(two2(D(1), D(9)), two2(mk(6), boom(&D(2)))) }; f(); });
    t("temps", &mut || { let f = || { let _z = D(0); (mk(1), mk(2).r(D(3)), mk(4), mk(5).r(boom(&D(6)))) }; f(); });
    t("early", &mut || { let f = || { let _z = D(0); (mk(1), mk(2).r(D(3)), mk(4), if c() { return None } else { mk(5) }) ; Some(1) }; f(); });
    t("early2", &mut || { let f = || -> Option<(D, bool, D, D)> { let _z = D(0); Some((mk(1), mk(2).r(D(3)), mk(4), if c() { return None } else { mk(5) })) }; f(); });
    t("early3", &mut || { let f = || -> (D, bool, D, D) { let _z = D(0); (mk(1), mk(2).r(D(3)), mk(4), if c() { return (D(91), true, D(92), D(93)) } else { mk(5) }) }; f(); });
}
