// Fragments of kind `path` before a `{`.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// pattern
mod s0 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:path, $e:expr) => { { let $p { x } = $e; x } }; } pub fn main() { say(m!(S, S { x: 4 })); }
}
// pattern match
mod s1 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:path, $e:expr) => { match $e { $p { x } => x } }; } pub fn main() { say(m!(S, S { x: 4 })); }
}
// const in condition
mod s2 {
use super::*;
const A: i64 = 3; macro_rules! m { ($p:path, $e:expr) => { if $e == $p { 1 } else { 2 } }; } pub fn main() { say(m!(A, 3)); say(m!(A, 4)); }
}
// const match head
mod s3 {
use super::*;
const A: i64 = 3; macro_rules! m { ($p:path) => { match $p { 3 => 1, _ => 2 } }; } pub fn main() { say(m!(A)); }
}
// loop head
mod s4 {
use super::*;
const A: i64 = 3; const B: bool = false; macro_rules! m { ($p:path, $q:path) => { for i in 0..$p { say(i); } while $q { } }; } pub fn main() { m!(A, B); }
}
// type positions
mod s5 {
use super::*;
struct S(i64); trait T { fn t(&self) -> i64; } macro_rules! m { ($t:path, $p:path) => { impl $t for $p { fn t(&self) -> i64 { self.0 } } impl $p { fn u() -> $p { S(4) } } fn mk() -> $p { S(5) } }; } m!(T, S); pub fn main() { say(mk().t()); say(S::u().t()); }
}
// where position
mod s6 {
use super::*;
struct S(i64); trait T { fn t(&self) -> i64; } impl T for S { fn t(&self) -> i64 { self.0 } } macro_rules! m { ($t:path) => { fn f<A: $t>(a: A) -> i64 { a.t() } fn g<A>(a: A) -> i64 where A: $t { a.t() } }; } m!(T); pub fn main() { say(f(S(1)) + g(S(2))); }
}
// call and tuple pattern
mod s7 {
use super::*;
struct S(i64); macro_rules! m { ($p:path) => { { let $p(x) = $p(3); x } }; } pub fn main() { say(m!(S)); }
}
// ident fragment literal
mod s8 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:ident) => { $p { x: 1 } }; } pub fn main() { say(m!(S).x); }
}
// const statement then block
mod s9 {
use super::*;
const A: i64 = 3; macro_rules! m { ($p:path) => { { let y = $p; { say(y); } if true { $p } else { $p } } }; } pub fn main() { say(m!(A)); }
}
// generic path in condition
mod s10 {
use super::*;
struct S<T>(T); impl S<u8> { const K: i64 = 3; } macro_rules! m { ($p:path) => { if $p == 3 { 1 } else { 2 } }; } pub fn main() { say(m!(S::<u8>::K)); }
}
// match arm value
mod s11 {
use super::*;
const A: i64 = 3; macro_rules! m { ($p:path) => { match 1 { 1 => $p, _ => { 5 } } }; } pub fn main() { say(m!(A)); }
}
// assign from literal
mod s12 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:path) => { let a; $p { x: a } = S { x: 5 }; say(a); }; } pub fn main() { m!(S); }
}
// block start literal
mod s13 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:path) => { { $p { x: 1 } } }; } pub fn main() { say(m!(S).x); }
}
// after semicolon literal
mod s14 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:path) => { { let y = 1; $p { x: y } } }; } pub fn main() { say(m!(S).x); }
}
// repeated impl
mod s15 {
use super::*;
struct S { x: i64 } struct R; trait T { fn t(&self) -> i64 { 3 } } macro_rules! m { ($($p:path),*) => { $(impl T for $p {})* }; } m!(S, R); pub fn main() { say(S { x: 1 }.t() + R.t()); }
}
// enum patterns
mod s16 {
use super::*;
enum E { A { x: i64 }, B { y: i64 }, C } macro_rules! m { ($e:expr, $p:path, $q:path, $r:path) => { match $e { $p { x } => x, $q { y } if y > 3 => 9, $q { .. } => 7, $r => 1 } }; } pub fn main() { say(m!(E::A { x: 5 }, E::A, E::B, E::C)); say(m!(E::B { y: 5 }, E::A, E::B, E::C)); say(m!(E::B { y: 1 }, E::A, E::B, E::C)); say(m!(E::C, E::A, E::B, E::C)); }
}
// nested pattern
mod s17 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:path, $q:path) => { { let ($p { x }, $q { x: y }) = (S { x: 1 }, S { x: 2 }); if let $p { x: 1 } = (S { x: 1 }) { say(8); } x + y } }; } pub fn main() { say(m!(S, S)); }
}
// fn return type path
mod s18 {
use super::*;
struct S { x: i64 } macro_rules! m { ($p:path) => { fn f() -> $p { S { x: 2 } } pub fn main() { let g = || -> $p { S { x: 3 } }; say(f().x + g().x); } }; } m!(S);
}
// ty impl
mod s19 {
use super::*;
struct S { x: i64 } trait T { fn t(&self) -> i64 { 3 } } macro_rules! m { ($p:ty) => { impl T for $p {} impl $p { fn f() -> $p { S { x: 2 } } } }; } m!(S); pub fn main() { say(S::f().t()); }
}
// supertrait position
mod s20 {
use super::*;
trait A { fn a(&self) -> i64 { 1 } } struct S; impl A for S {} macro_rules! m { ($t:path) => { trait B: $t { fn b(&self) -> i64 { self.a() + 1 } } impl B for S {} fn f<X>(x: X) -> i64 where X: Copy + $t { x.a() } fn g<X: Copy>(x: X) -> i64 where X: $t { x.a() } }; } m!(A); impl Clone for S { fn clone(&self) -> S { S } } impl Copy for S {} pub fn main() { say(S.b() + f(S) + g(S)); }
}
// where on type
mod s21 {
use super::*;
trait A { fn a(&self) -> i64 { 1 } } struct S; impl A for S {} macro_rules! m { ($t:path, $s:path) => { struct W<X> where X: $t { x: X } impl<X> A for W<X> where X: $t {} fn h() -> i64 where $s: $t { S.a() } }; } m!(A, S); pub fn main() { say(W { x: S }.a() + h()); }
}
fn main() {
    s0::main(); ch(10);
    s1::main(); ch(10);
    s2::main(); ch(10);
    s3::main(); ch(10);
    s4::main(); ch(10);
    s5::main(); ch(10);
    s6::main(); ch(10);
    s7::main(); ch(10);
    s8::main(); ch(10);
    s9::main(); ch(10);
    s10::main(); ch(10);
    s11::main(); ch(10);
    s12::main(); ch(10);
    s13::main(); ch(10);
    s14::main(); ch(10);
    s15::main(); ch(10);
    s16::main(); ch(10);
    s17::main(); ch(10);
    s18::main(); ch(10);
    s19::main(); ch(10);
    s20::main(); ch(10);
    s21::main(); ch(10);
}
