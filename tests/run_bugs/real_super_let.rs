#![feature(super_let)]
use std::cell::Cell;
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn see(d: &D) -> usize { println!("see {}", d.0); d.0.len() }
macro_rules! keep { ($e:expr) => {{ super let mut x = $e; &mut x }}; }
fn lab(n: u8) -> usize { let l = 'a: { if n == 0 { break 'a 7; } see(keep!(D("lab"))) }; println!("after lab"); l }
fn way(n: u8) { let r: &D = if n > 1 { println!("way"); keep!(D("one")) } else { keep!(D("two")) }; println!("got {}", r.0); }
fn early(n: u8) -> Option<usize> { let a = keep!(D("early")); let v = see(keep!(D("inner"))) + if n == 0 { None? } else { 1 }; println!("{}", a.0); Some(v) }
fn main() {
    let a = keep!(D("a"));
    println!("a is {}", a.0);
    *a = D("a2");
    let n = see(keep!(D("stmt"))) + see(&D("tmp"));
    println!("{n}");
    let b = { super let z = D("z"); super let y = &D("y"); let c = D("c"); see(&c); (&z, y) };
    println!("b {} {}", b.0.0, b.1.0);
    match keep!(D("m")) { D(s) => println!("in {s}") }
    let _ = keep!(D("under"));
    lab(0); lab(1); way(1); way(2); println!("{:?} {:?}", early(0), early(1));
    for i in 0..2 { let q = keep!(Cell::new(i)); q.set(q.get() + 1); println!("{}", q.get()); }
    let t = { super let (p, ref q) = (D("p"), D("q")); (&*{ see(&p); q }, 1) };
    println!("{}", t.0.0);
    let f = std::pin::pin!(async { 5u8 }); let _ = f;
    println!("end");
}
