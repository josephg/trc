// edition: 2024
#![allow(warnings)]
pub struct R(pub u8); impl Drop for R { fn drop(&mut self) {} }
fn a(c: bool) { if c { [&R(1)] } else { [&R(2)] }; }
fn b(c: bool) { let _ = if c { [&R(1)] } else { [&R(2)] }; }
fn c(c: bool) { let x = if c { [&R(1)] } else { [&R(2)] }; x[0].0; }
fn d(c: bool) { match c { true => [&R(1)], _ => [&R(2)] }; }
fn e(c: bool) { let y = { [&R(1)] }; y[0].0; }
fn f(c: bool) { { [&R(1)] }; }
fn h(c: bool) { if c { Some(&R(1)) } else { None }; }
fn i(c: bool) { if c { [&R(1).0] } else { [&R(2).0] }; }
fn main() {}
fn m(c: bool) -> usize { let v = vec![if c { [&R(1)].len() } else { [&R(2)].len() }]; v.len() }
fn n(c: bool) { let o = Some(R(1)); if c { o.as_ref().map(|r| r.0) } else { None }; if c { vec![&R(1)] } else { vec![] }; }
fn o(c: bool) { let s = String::new(); if c { s.clone().as_str().chars() } else { s.chars() }; }
