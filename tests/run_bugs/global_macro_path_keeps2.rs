// The same in tuples, structs, blocks and arms.
use std::pin::{pin, Pin};
struct R(u32); impl Drop for R { fn drop(&mut self) { println!("drop {}", self.0); } }
struct S<'a> { p: Pin<&'a mut R>, n: u8 }
mod m { pub struct T<'a> { pub r: &'a super::R } pub struct U<'a>(pub &'a super::R); }
macro_rules! id { ($e:expr) => { $e } }
fn a() { let p = &pin!(R(1)); println!("a {}", p.0); }
fn b() { let p = &std::pin::pin!(R(2)); println!("b {}", p.0); }
fn c() { let p = &::std::pin::pin!(R(3)); println!("c {}", p.0); }
fn d() { let p = (std::pin::pin!(R(4)), 1); println!("d {}", p.0.0); }
fn e() { let p = (::std::pin::pin!(R(5)), pin!(R(6))); println!("e {} {}", p.0.0, p.1.0); }
fn f() { let s = S { p: ::std::pin::pin!(R(7)), n: 1 }; println!("f {} {}", s.p.0, s.n); }
fn g() { let s = S { p: std::pin::pin!(R(8)), n: 1 }; println!("g {} {}", s.p.0, s.n); }
fn h() { let t = ::core::convert::identity(m::T { r: &R(9) }.r.0); println!("h {t}"); }
fn i() { let t = crate::m::T { r: &R(10) }; println!("i {}", t.r.0); }
fn j() { let t = id!(::std::pin::pin!(R(11))); println!("j {}", t.0); }
fn k() { let t = { ::std::pin::pin!(R(12)) }; println!("k {}", t.0); }
fn l(n: u8) { let t = if n > 1 { ::std::pin::pin!(R(13)) } else { std::pin::pin!(R(14)) }; println!("l {}", t.0); }
fn m_() { let a = ::std::format_args!("{}", 1).to_string(); let t = m::U(&R(15)); println!("m {a} {}", t.0.0); }
fn n() { let ref t = ::std::pin::pin!(R(16)); println!("n {}", t.0); }
fn main() { a(); b(); c(); d(); e(); f(); g(); h(); i(); j(); k(); l(1); l(2); m_(); n(); }
