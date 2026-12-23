// `use` of what every module has: macros, types, traits and variants of the prelude.
use Option as O; use Clone as Cl; use Vec as V; use None as N; use String as S2;
#[derive(Clone)] struct A;
fn f<T: Cl>(t: &T) -> O<T> { O::Some(t.clone()) }
fn preluded() { println!("{} {}", f(&A).is_some(), matches!(f(&1), N)); let v: V<S2> = V::new(); println!("{}", v.len()); { use Some as S; use Result as R; let r: R<u8, ()> = Ok(1); println!("{:?} {r:?}", S(1)); } }
use println as p; use vec as v; use matches as mm; use assert as aa; use u8 as b;
mod m { macro_rules! vec { () => { 5 } } pub(crate) use vec; }
mod n { pub mod vec { pub fn f() -> i32 { 6 } } pub mod b { use super::vec; pub fn g() { let v = vec![vec::f()]; println!("{v:?}"); } } }
fn main() {
    preluded(); let x: V<b> = v![1]; p!("{x:?}"); aa!(mm!(O::Some(1), Some(1)));
    { use format_args as f; use m::vec; p!("{} {}", f!("{}", 1), vec!()); }
    n::b::g(); use std::println as q; q!("q");
}
