#![feature(coroutines, coroutine_trait, stmt_expr_attributes)]
use std::ops::{Coroutine, CoroutineState::{self, *}};
use std::pin::Pin;
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn all<G: Coroutine<(), Yield = u32, Return = String> + Unpin>(mut g: G) { loop { match Pin::new(&mut g).resume(()) { Yielded(x) => println!("y {x}"), Complete(s) => { println!("done {s}"); break; } } } }
fn adder() -> impl Coroutine<i32, Yield = i32, Return = ()> { #[coroutine] |mut x: i32| { let mut sum = 0; loop { sum += x; x = yield sum; if x == 0 { return; } } } }
fn step(g: Pin<&mut dyn Coroutine<String, Yield = usize, Return = Vec<String>>>, s: &str) { println!("{:?}", g.resume(s.to_string())); }
fn main() {
    all(#[coroutine] || { yield 1; for i in 10..13 { yield i; } let d = D("in"); yield 2; drop(d); "end".to_string() });
    let mut a = adder();
    for i in [1, 2, 3, 0] { println!("{:?}", Pin::new(&mut a).resume(i)); }
    let mut g = Box::pin(#[coroutine] static |a: String| { let r = &a; let b = yield r.len(); let v = vec![r.clone(), b]; let c = yield v.len(); let _d = D("late"); let e = yield c.len(); vec![a, c, e] });
    step(g.as_mut(), "one"); step(g.as_mut(), "three"); step(g.as_mut(), "go"); step(g.as_mut(), "x");
    // Dropped at each point.
    for n in 0..4 {
        println!("- {n}");
        let up = D("up");
        let mut g = #[coroutine] move |s: String| { let a = D("a"); let t = yield (D("given"), s); let _b = D("b"); let u = yield (D("two"), t); drop(a); let _ = yield (D("three"), u); let _c = &up; };
        for i in 0..n { match Pin::new(&mut g).resume(format!("s{i}")) { CoroutineState::Yielded((d, s)) => println!("{} {s}", d.0), Complete(()) => println!("c") } }
    }
    let mut e = #[coroutine] |x: u8| { let y: u8 = (yield x) + (yield x + 1); println!("sum {y}"); };
    println!("{:?} {:?} {:?}", Pin::new(&mut e).resume(1), Pin::new(&mut e).resume(2), Pin::new(&mut e).resume(3));
}
