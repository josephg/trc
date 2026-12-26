pub struct In(pub u8); pub struct Mo { pub a: Vec<In>, pub b: Vec<In>, pub c: Option<In> } pub const fn is<'s, T: Iterator<Item = (&'s str, u8)>>(v: T) -> T { v }
fn a() {} impl Mo { pub fn it(&self) -> impl Iterator<Item = &In> { self.a.iter().chain(&self.b).chain(&self.c).chain(&self.b).chain(&self.c).chain(&self.b).chain(&self.c).chain(&self.b).chain(&self.c).chain(&self.b).chain(&self.c) } }
fn b(s: &str) -> usize { use std::iter::{empty, once}; is(empty().chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1))).chain(once((s, 1)))).count() }
fn c(m: &Mo) -> Vec<&u8> { m.a.iter().chain(&m.b).chain(&m.c).chain(&m.b).chain(&m.c).chain(&m.b).chain(&m.c).chain(&m.b).chain(&m.c).map(|x| &x.0).collect() }
fn main() {}
