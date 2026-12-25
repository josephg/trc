// flags: --edition 2018
// What `rust_2021_incompatible_closure_captures` and `if_let_rescope` do not tell of: nothing changes there.
#![deny(rust_2021_incompatible_closure_captures, if_let_rescope)]
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("d{}", self.0); } }
impl D { fn get(&self) -> Option<u8> { Some(self.0) } }
fn eat(_: impl Sized) -> Option<u8> { None }
fn main() {
    let (t, u, v) = ((D(1), 2), (String::from("a"), String::from("b")), (D(3), D(4)));
    let c = || { let _t = t.1; let _u = u.0; };
    c();
    let d = || { let _v = v; };
    d();
    let w = (std::collections::HashMap::from([(1, String::new())]), Some(std::rc::Rc::new(5)));
    let m = || { let _m = w.0; };
    m();
    let e = || println!("{}", t.0.0);
    e();
    if let Some(n) = D(5).get() { println!("{n}"); }
    if let None = eat(D(6)) { println!("eaten"); } else { println!("no"); }
    if let Some(n) = t.0.get() { println!("{n}"); } else { println!("no"); }
    if let Some(n) = String::from("ab").len().checked_sub(1) { println!("{n}"); } else { println!("no"); }
}
