// edition: 2024
#![allow(warnings)]
use std::future::Future; fn eat<T>(_: T) {} fn run<F: Future>(_: F) -> F::Output { loop {} } async fn later(x: &String) -> &String { x } fn all(x: &Vec<String>) -> impl Iterator<Item = &String> { x.iter() } trait Tk<'a> { fn t(&self, x: &'a u8); } struct Loud<'a>(&'a String); impl Drop for Loud<'_> { fn drop(&mut self) {} } trait Gt<'a> { fn gt(self) -> &'a u8; } impl<'a> Gt<'a> for &'a u8 { fn gt(self) -> &'a u8 { self } }
struct Dd<'a>(&'a str); impl PartialEq for Dd<'static>{fn eq(&self,o:&Self)->bool{true}} fn f0<'a>(a: &'a str) { let d = Dd("x"); let e = d == d; }
trait M1 { fn m(&self); } impl<T: ?Sized> M1 for T { fn m(&self) {} } fn f1(x: &str) { x.m(); (&x).m(); let v = String::new(); v.as_str().m(); }
trait H2<'a> { type O; fn h(&self, x: &'a u8) -> Self::O; } fn f2<B: for<'a> H2<'a, O = u8>>(b: B) { let x = 1u8; b.h(&x); }
fn f4(v: &mut Vec<u8>) -> &u8 { let r: &Vec<u8> = v; &r[0] }
fn f5(v: &mut Vec<u8>) { let r: &Vec<u8> = v; eat(r.len()); v.push(1); }
fn f6(v: &mut Vec<u8>) { fn g(x: &Vec<u8>) {} g(v); v.push(1); g(v); v.push(2); }
fn f7<'a>(v: &'a mut Vec<&'static u8>) -> &'a Vec<&'a u8> { v }
fn f8() { let mut w = vec![String::new()]; { let l = all(&w).count(); } w.clear(); for x in all(&w) { eat(x) } w.clear(); }
async fn f9() { let mut w = String::new(); { let l = later(&w).await; eat(l); } w.push('a'); }
fn two<'a, 'b>(x: &'a u8, y: &'b u8) -> impl Iterator<Item = &'a u8> + use<'a, 'b> { std::iter::once(x) } fn f10() { let x = 1; let mut y = 2; let l = two(&x, &y).next(); y = 3; eat(l); }
fn f11<I: Iterator<Item = &'static u8>>(mut i: I) -> &'static u8 { i.next().unwrap() }
fn f12<'a, I: Iterator<Item = &'a u8> + 'a>(i: I) -> impl Iterator<Item = &'a u8> + 'a { i.filter(|x| **x > 1) }
