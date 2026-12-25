#![allow(warnings)]
#[derive(Debug, Clone)] pub struct B(pub u8, pub String);
impl B { pub fn r(&self) -> &u8 { &self.0 } pub fn d(self) -> u8 { 1 } pub fn m(&mut self) -> u8 { 2 } pub fn s(&self) -> &str { &self.1 } pub fn n(&self) -> u8 { 1 } }
fn d() { let mut b = B(1, String::new()); println!("{b:?} {}", b.m()); }
fn f() { let mut b = B(1, String::new()); println!("{} {}", b.m(), b.s()); }
fn g() { let mut b = B(1, String::new()); println!("{} {}", b.n(), b.m()); }
fn h() { let mut b = B(1, String::new()); println!("{} {}", b.s().len(), b.m()); println!("{}", b.d()); }
fn i() { let mut b = B(1, String::new()); assert!(b.s().is_empty(), "{} {}", b.s(), b.n()); b.m(); }
fn j() { let mut b = B(1, String::new()); println!("{} {}", b.s().to_string(), b.m()); let t = format!("{}", b.s()); b.m(); drop(t); }
fn n() { let mut b = B(1, String::new()); println!("{:?} {}", b.0, { b.1 = String::new(); 1 }); }
fn p() { let b = B(1, String::new()); println!("{b:?} {}", b.clone().d()); println!("{} {b:?} {w}", b.r(), w = b.n()); }
fn r(c: bool) { let mut v = vec![1, 2]; println!("{} {} {}", if c { "a" } else { "b" }, v.len(), match v.pop() { Some(x) => x, None => return }); }
fn s(v: &mut Vec<u8>) { panic!("{} {:?}", v.len(), v.pop()); }
fn u(v: &[u8]) -> String { let mut t = 0; let s = format!("{:?} {}", v, v.iter().map(|x| { t += 1; *x }).count()); s + &t.to_string() }
fn w() { let mut v = vec![1]; println!("{:?} {:?}", v.len(), &mut v); println!("{:?} {:?}", &v, &v); }
fn main() {}
