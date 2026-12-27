// Which `mut` is in vain; the borrow checker knows. rustc 1.101 names the same places.
#![allow(dead_code, unused_variables, unused_assignments)]
use std::collections::HashMap;
fn takes(mut v: Vec<u8>) -> usize { v.len() }
fn needs(mut v: Vec<u8>) -> usize { v.push(1); v.len() }
struct S { a: Vec<u8>, b: u8 }
impl S { fn own(mut self) -> u8 { self.b } fn own2(mut self) -> Self { self.b += 1; self } fn chg(&mut self) { self.b = 1 } }
fn refs(mut r: &mut u8, mut p: &mut S) { *r = 1; p.b = 2; p.a.push(1); }
fn reset<'a>(mut r: &'a mut u8, q: &'a mut u8) { if *r == 1 { r = q; } *r = 1; }
fn closure() { let mut f = || 1; f(); let mut n = 0; let mut g = || n += 1; g(); let mut m = 0; let h = |mut a: u8| { a += 1; a }; h(m); }
fn pat(o: Option<(u8, Vec<u8>)>, l: Result<u8, u8>) {
    let (mut a, mut b) = (1, 2); b += 1;
    if let Some((mut c, mut d)) = o { d.clear(); println!("{c}"); }
    for mut i in 0..2 { println!("{i}"); } for mut i in 0..2 { i += 1; }
    match l { Ok(mut e) | Err(mut e) => { println!("{e}"); } }
    match l { Ok(mut e) | Err(mut e) => { e += 1; } }
    while let Some(mut z) = None::<u8> { let _ = z; }
}
async fn later(mut v: Vec<u8>, mut w: Vec<u8>) { let mut y = 1; std::future::ready(y).await; let mut z = 1; std::future::ready(()).await; z += 1; w.push(1); let k = async { let mut u = 1; std::future::ready(()).await; u }; k.await; }
fn late(c: bool) { let mut x; if c { x = 1 } else { x = 2 } println!("{x}"); let mut y; loop { y = 1; if c { break } } let mut z; z = 1; z = 2; let mut only: u8; }
fn boxed() { let mut b = Box::new(1); *b = 2; let mut c = Box::new(1); println!("{c}"); let mut r = std::cell::RefCell::new(1); *r.borrow_mut() = 2; }
fn it() { let mut m = HashMap::new(); m.insert(1, 2); let mut n: HashMap<u8, u8> = HashMap::new(); println!("{}", n.len()); let mut i = m.iter(); for x in i {} let mut j = m.iter(); j.next(); let mut arr = [1, 2]; arr[0] = 3; let mut brr = [1, 2]; println!("{}", brr[0]); }
fn dead() { return; let mut q = 1; q += 1; }
fn refmut(mut t: (u8, u8)) { let (ref mut a, _) = t; *a = 1; let mut s = S { a: vec![], b: 1 }; let S { ref mut b, .. } = s; *b = 2; match s { S { a: ref mut c, .. } => c.clear() } }
macro_rules! make { ($n:ident) => { fn $n() { let mut x = 1; println!("{x}"); } } } make!(made);
macro_rules! arg { ($p:pat) => { let $p = 1; } } fn args() { arg!(mut x); }
fn mv() { let mut v = vec![1]; let c = move || { v.push(1); }; let mut w = vec![1]; std::thread::spawn(move || w.len()); let mut c = c; c(); }
unsafe fn raw() { let mut x = 1; let p = &raw mut x; let mut y = 1; let q = std::ptr::addr_of!(y); }
fn gen<T: Iterator<Item = u8>>(mut t: T, mut u: T) { t.next(); drop(u); }
