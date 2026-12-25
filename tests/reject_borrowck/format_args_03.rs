// E0506
#![allow(warnings)]
#[derive(Debug, Clone)] pub struct B(pub u8, pub String);
impl B { pub fn r(&self) -> &u8 { &self.0 } pub fn d(self) -> u8 { 1 } pub fn m(&mut self) -> u8 { 2 } pub fn s(&self) -> &str { &self.1 } pub fn n(&self) -> u8 { 1 } }
fn c() { let mut b = B(1, String::new()); let s = format!("{} {}", b.s(), { b.0 = 2; 1 }); } //~ ERROR
fn main() {}
