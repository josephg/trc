// Closures that macros of the same name make in several fns, a private method beside that of a trait, and others.
fn out(n: i32) { println!("{n}"); }
mod p12 { use super::*; macro_rules! p { ($p:pat) => { |$p: (i32, i32)| 1 } }
    pub fn run() { out(p!((a, b))((1, 2))); }
}
mod p13 { use super::*; macro_rules! p { ($p:pat, $e:expr) => { |$p: (i32, i32)| $e } }
    pub fn run() { out(p!((a, b), a + b)((1, 2))); }
}
mod t { pub struct S; impl S { fn f(&self) -> i32 { 1 } } pub trait T { fn f(&self) -> i32; } impl T for S { fn f(&self) -> i32 { 2 } } }
fn main() { p12::run(); p13::run(); use t::T; out(t::S.f());
    let x: u8 = !0; let q = 128; assert!(-q == -128i32); 
    let mut v = [String::from("a"), String::from("b")]; v = [String::from("c"), String::new()]; println!("{v:?}");
    let v2: Vec<i32> = vec![1, 2, 3]; println!("{x} {}", v2.iter().filter(|x| **x > 1).count());
}
