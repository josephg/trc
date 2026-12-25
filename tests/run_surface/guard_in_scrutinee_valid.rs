#![allow(warnings)]
use std::cell::{RefCell, Ref}; use std::sync::Mutex;
pub fn eat<T>(_: T) {}
fn a(s: RefCell<Option<u8>>) { let _s = matches!(*s.borrow(), Some(_)); eat(s); async move { }; }
fn b(s: RefCell<Option<u8>>) { let _s = matches!(*s.borrow(), Some(_)); eat(s); || 1; }
fn c(s: RefCell<Option<u8>>) { let _s = matches!(*s.borrow(), Some(_)); eat(s); }
fn d(s: RefCell<Option<u8>>) { let _s = s.borrow().is_some(); eat(s); async { }; }
fn e(s: RefCell<Option<u8>>) { let _s = *s.borrow(); eat(s); async { }; }
fn f(s: RefCell<Option<u8>>) { let x = match *s.borrow() { Some(_) => 1, None => 2 }; eat(s); async { }; }
fn g(s: Mutex<Option<u8>>) { let x = match *s.lock().unwrap() { Some(ref v) => *v, None => 2 }; eat(s); async { }; }
fn h(s: RefCell<Option<u8>>) { if let Some(_) = *s.borrow() { } eat(s); async { }; }
fn i(s: RefCell<Option<u8>>) { let x = { let r = s.borrow(); r.is_some() }; eat(s); async { }; }
fn j(s: RefCell<String>) { let x = match s.borrow().as_str() { "a" => 1, _ => 2 }; eat(s); let c = async move { x }; }
fn l(s: RefCell<Option<u8>>) { async { let _s = matches!(*s.borrow(), Some(_)); eat(s); }; }
fn m(s: RefCell<Option<u8>>, t: RefCell<u8>) { match (&*s.borrow(), *t.borrow()) { (Some(x), 1) => { *t.borrow_mut() = *x; } _ => {} } eat(s); eat(t); || 1; }
fn n(s: RefCell<Vec<u8>>) { for x in s.borrow().iter() { } eat(s); || 1; }
fn o(s: RefCell<(u8, String)>) { while s.borrow().0 == 1 { } let (a, ref b) = *s.borrow(); eat(s.borrow().1.clone()); || 1; }
fn p(s: RefCell<Vec<u8>>) { let Some(x) = s.borrow().first().copied() else { return }; let [ref y, ..] = s.borrow()[..] else { return }; eat(*y); || 1; }
fn q(s: RefCell<Vec<u8>>) { let [y, ..] = s.borrow()[..] else { return }; eat(s); || 1; }
fn r(s: RefCell<Option<u8>>) -> u8 { match *s.borrow() { Some(x) => return x, None => {} } loop { match *s.borrow() { Some(_) => break, None => {} } } drop(s); (|| 1)() }
fn main() {}
