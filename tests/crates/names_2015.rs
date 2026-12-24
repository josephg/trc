// Paths that a macro of edition 2015 writes into a newer crate begin in its root, or are of a crate; parameters without a name.
//@ a.rs: ; --edition 2015
pub struct Path;
#[macro_export] macro_rules! imports { () => { use import::Path; use std::collections::LinkedList; fn absolute() -> usize { let _ = ::import::Path; ::std::collections::LinkedList::<u8>::new().len() + LinkedList::<u8>::new().len() } } }
#[macro_export] macro_rules! twice { () => { use Twice; type A = ::a::Path; } }
#[macro_export] macro_rules! root { ($n:ident) => { use $n as Given; use import::{self, Path as Other}; } }
#[macro_export] macro_rules! anon { ($t:ident $u:ty) => { pub trait T { fn m($t) -> i32 { 1 } fn n(&self, $u, u8) -> i32 { 2 } } } }
#[macro_export] macro_rules! anon_tt { ($t:tt) => { pub trait U { fn m($t) -> i32; } } }
//@ main.rs: a ; --edition 2021
mod import { pub struct Path; impl Path { pub fn f(&self) -> i32 { 5 } } }
mod a { pub struct Path; }
pub struct Twice(pub i32);
::a::anon!(u8 &str); ::a::anon_tt!(u8);
impl T for () {} impl U for () { fn m(_: u8) -> i32 { 3 } }
mod check {
    pub struct Twice;
    mod inner { ::a::imports!(); pub fn f() -> i32 { Path.f() + absolute() as i32 } }
    mod other { ::a::twice!(); pub fn f() -> i32 { let _: A = crate::a::Path; Twice(6).0 } }
    mod third { pub struct Here(pub i32); mod below { pub struct Here(pub i32); } ::a::root!(Here); pub fn f() -> i32 { Given(1).0 + Other.f() + import::Path.f() } }
    pub fn f() { println!("{} {} {}", inner::f(), other::f(), third::f()); }
}
fn main() { check::f(); println!("{} {} {}", <() as T>::m(1), ().n("", 1), <() as U>::m(1)); }
//@ expected
5 6 11
1 2 3
