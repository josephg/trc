use std::panic::Location; type L = &'static Location<'static>;
#[track_caller] fn own() -> L { Location::caller() }
struct S; impl S { #[track_caller] fn m(&self) -> L { Location::caller() } #[track_caller] fn n() -> L { Location::caller() } }
trait T { #[track_caller] fn t(&self) -> L { Location::caller() } } impl T for S {} impl std::ops::Index<u8> for S { type Output = u8; #[track_caller] fn index(&self, _: u8) -> &u8 { show(Location::caller()); &5 } }
impl std::ops::Add for S { type Output = u8; #[track_caller] fn add(self, _: S) -> u8 { show(Location::caller()); 5 } }
fn show(l: L) { println!("{}:{}", l.line(), l.column()); }
// prints places
fn main() {
    show(own()); show((own)()); let f = own; show(f()); show((f)()); show(S.m()); show(S::n()); show(S::m(&S)); show(S .m ()); show(<S>::n()); show(<S as T>::t(&S)); show(S.t());
    let _ = S[3]; let _ = S + S; let _ = 3 + S [4]; show(  own
       ()); show([own][0]());
    // There a panic ends the program.
    if cfg!(target_family = "wasm") { return; }
    let x: Option<u8> = None; let r = std::panic::catch_unwind(|| x.unwrap()); let _ = std::panic::catch_unwind(|| x .expect("b")); let v = vec![1]; let _ = std::panic::catch_unwind(|| v[3]); drop(r);
}
