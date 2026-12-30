// edition: 2024
#![feature(coroutines, coroutine_trait, stmt_expr_attributes, gen_blocks, async_iterator, yield_expr)]
// Coroutines, `gen` blocks and fns: what goes in and out, drops halfway, calls after the end, panics.
use std::{ops::{Coroutine, CoroutineState}, panic::{catch_unwind, AssertUnwindSafe}, pin::{pin, Pin}, async_iter::AsyncIterator, task::{Context, Poll, Waker}};
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
gen fn count(n: u32) -> u32 { let _d = D("count"); for i in 0..n { yield i } }
async gen fn slow(n: u32) -> String { for i in 0..n { std::future::ready(()).await; yield format!("s{i}") } }
fn unpin<T: Unpin>(_: &T) {}
fn main() {
    // Nothing catches a panic there.
    if cfg!(target_family = "wasm") { return; }
    if cfg!(target_family = "wasm") { return; } // panics end the program there
    let mut c = #[coroutine] |mut x: u32| { let _d = D("c"); while x < 10 { x += yield x * 2; } let s = yield 100; format!("{s} {x}") };
    unpin(&c);
    for i in 3..9 { let r = Pin::new(&mut c).resume(i); println!("{r:?}"); if let CoroutineState::Complete(_) = r { break } }
    println!("{}", catch_unwind(AssertUnwindSafe(|| Pin::new(&mut c).resume(1))).is_err());
    let mut e = #[coroutine] |x: u8| { let y: u8 = (yield x) + (yield x + 1); println!("sum {y}"); };
    for i in 1..4 { println!("{:?}", Pin::new(&mut e).resume(i)) }
    let mut g = #[coroutine] |d: D| { println!("first {}", d.0); let e: D = yield 1; println!("second {}", e.0); yield 2; };
    println!("{:?}", Pin::new(&mut g).resume(D("one"))); println!("{:?}", Pin::new(&mut g).resume(D("two"))); drop(g);
    let mut s = pin!(#[coroutine] static || { let a = [1, 2, 3]; let r = &a; yield r[0]; yield r[2]; });
    println!("{:?} {:?} {:?}", s.as_mut().resume(()), s.as_mut().resume(()), s.as_mut().resume(()));
    println!("{:?}", count(4).map(|x| x * x).collect::<Vec<_>>());
    let mut it = count(9); it.next(); it.next(); drop(it); println!("dropped");
    let v = vec![1, 2, 3]; let mut it = gen { for x in &v { if *x == 3 { return } yield x } };
    println!("{:?} {:?} {:?} {:?}", it.next(), it.next(), it.next(), it.next());
    let mut a = pin!(slow(3)); let mut cx = Context::from_waker(Waker::noop());
    while let Poll::Ready(x) = a.as_mut().poll_next(&mut cx) { println!("{x:?}"); if x.is_none() { break } }
    let mut bad = gen { let _d = D("bad"); yield 1; if true { panic!("in gen") } };
    bad.next(); println!("{}", catch_unwind(AssertUnwindSafe(|| bad.next())).is_err());
    println!("{:?}", { let mut n = 0; for x in (gen { yield 5; yield 6 }) { n += x } n });
}
