// lifetimes
#![allow(warnings)]
// Methods of constants: of those whose value has a drop, behind another method, and with `&mut`.
struct D(u8, Option<String>); impl D { fn me(&self) -> &D { self } fn new(&self) -> D { D(1, None) } fn e(&mut self) -> &mut u8 { &mut self.0 } }
struct P(u8); impl Drop for P { fn drop(&mut self) {} } impl P { fn r(&self) -> &u8 { &self.0 } }
const N: D = D(1, None);
const Q: P = P(1);
fn u<T>(_: T) {}
fn main() {
    let a = N.me(); u(a); let k = 1;
    u(k);
    let c = N.new().me(); u(c); //~ ERROR
}
fn b() { let d = N.e(); u(d); } //~ ERROR
fn c() { let e = Q.r(); u(e); } //~ ERROR
