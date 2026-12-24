// Temporaries that live longer than the block, the arm or the macro they are made in, over an `.await` and a `yield`.
#![feature(coroutines, coroutine_trait, stmt_expr_attributes)]
use std::{future::Future, ops::{Coroutine, CoroutineState}, pin::{Pin, pin}, task::{Context, Poll, Waker}};
struct Y(u8);
impl Future for Y { type Output = u8; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u8> { if self.0 == 0 { return Poll::Ready(7); } self.0 -= 1; Poll::Pending } }
struct D(u64, [u64; 3]);
impl D { fn get(&self) -> u64 { self.0 + self.1.iter().sum::<u64>() } }
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
#[inline(never)] fn d(x: u64) -> D { D(x, [x, x + 1, x + 2]) }
#[inline(never)] fn n(x: u64) -> [u64; 4] { [x, x + 1, x + 2, x + 3] }
fn sum(x: &[u64; 4]) -> u64 { x.iter().sum() }
fn two(x: &D, y: u8) -> u64 { x.get() + y as u64 }
macro_rules! cases { ($($name:ident: $body:block)*) => { fn all() { $( println!("{}", stringify!($name)); run(async { $body }); )* } } }
cases! {
    plain: { let x = &d(1); let y = &n(1); Y(1).await; x.get() + sum(y) }
    block: { let x = { &d(1) }; let y = { &n(1) }; Y(1).await; x.get() + sum(y) }
    nested: { let x = { let _a = 1; { &d(1) } }; let y = { let _a = 1; { &n(1) } }; Y(1).await; x.get() + sum(y) }
    unsafe_block: { let y = unsafe { &n(1) }; Y(1).await; sum(y) }
    branches: { let c = std::hint::black_box(true); let x = if c { &d(1) } else { &d(2) }; let y = if c { &n(1) } else { &n(2) }; Y(1).await; x.get() + sum(y) }
    fields: { let (x, y) = (&d(1), [&n(1), &n(2)]); let z = Some(&n(3)); Y(1).await; x.get() + sum(y[0]) + sum(y[1]) + sum(z.unwrap()) }
    block_fields: { let (x, y) = { (&d(1), [&n(1), &n(2)]) }; Y(1).await; x.get() + sum(y[0]) + sum(y[1]) }
    by_ref: { let ref x = d(1); let ref y = n(1); Y(1).await; x.get() + sum(y) }
    block_by_ref: { let ref y = { n(1) }; Y(1).await; sum(y) }
    arguments: { two(&d(1), Y(1).await) + two({ &d(2) }, Y(1).await) }
    argument_blocks: { let r = sum({ let _a = 1; &n(5) }) + Y(1).await as u64; r }
    format: { let a = format_args!("{} {:?}", d(1).get(), n(1)).to_string(); Y(1).await; println!("{a}"); 1 }
    format_later: { let a = format_args!("{} {:?} {}", n(1)[1], n(2), d(4).get()); let b = { format_args!("{:?} {a}", n(3)) }; Y(1).await; println!("{a}"); Y(1).await; println!("{b}"); 1 }
    pinned_same_line: { let (mut a, y) = (pin!(async { let a = n(1); Y(1).await; sum(&a) }), &n(4)); Y(1).await; Y(1).await; a.as_mut().await + sum(y) }
    pinned_in_if: { let c = std::hint::black_box(true); let y = if c { pin!(n(1)) } else { pin!(n(2)) }; Y(1).await; sum(&y) }
    pinned_value: { let y = pin!(n(1)); Y(1).await; let z = Some(pin!(n(2))); Y(1).await; sum(&y) + sum(&z.unwrap()) }
    matched: { match &n(1) { y => { Y(1).await; sum(y) } } }
    matched_block: { match { &n(1) } { y => { Y(1).await; Y(2).await; sum(y) } } }
    if_let: { if let Some(x) = Some(&d(1)) { Y(1).await; x.get() } else { 0 } }
    if_let_block: { if let Some(x) = { Some(&n(1)) } { Y(1).await; sum(x) } else { 0 } }
    while_let: { let mut k = 0; let mut s = 0; while let Some(x) = { Some(&n(k)).filter(|_| k < 3) } { Y(1).await; s += sum(x); k += 1; } s }
    for_loop: { let mut s = 0; for x in { &n(1) } { Y(1).await; s += *x; } s }
    let_else: { let Some(x) = ({ Some(&n(1)) }) else { return 0 }; Y(1).await; sum(x) }
    pinned_in_block: { let mut w = { pin!(async { let a = n(1); Y(1).await; sum(&a) }) }; Y(1).await; w.as_mut().await }
    pinned_in_arm: { let mut w = match 1 { 1 => pin!(async { let a = n(1); Y(1).await; sum(&a) }), _ => unreachable!() }; Y(1).await; Y(1).await; w.as_mut().await }
    pinned_twice: { let mut w = pin!(pin!(async { let a = n(1); Y(1).await; sum(&a) })); Y(1).await; w.as_mut().await }
    pinned_argument: { async fn f(w: Pin<&mut Y>, x: u8) -> u64 { Y(1).await; w.await as u64 + x as u64 } f(pin!(Y(2)), Y(1).await).await }
    pinned_loop: { let mut s = 0; for i in 0..3 { let mut w = pin!(async { let a = n(i); Y(1).await; sum(&a) }); Y(1).await; s += w.as_mut().await; } s }
    slice: { let y: &[u64] = { &n(1) }; Y(1).await; y.iter().sum() }
    object: { let y: &dyn std::fmt::Debug = { &n(1) }; Y(1).await; println!("{y:?}"); 0 }
    constant: { let y: &'static [u64; 2] = { &[1, 2] }; Y(1).await; y[0] }
}
fn gives() {
    let mut c = pin!(#[coroutine] static || { let x = { &n(1) }; yield 1; yield sum(x); let y = pin!(n(2)); yield 2; yield sum(&y); for z in { &n(7) } { yield *z; } match { &d(3) } { z => { yield 3; yield z.get(); } } });
    while let CoroutineState::Yielded(x) = c.as_mut().resume(()) { waste(); println!("yields {x}"); }
}
/// Overwrites the stack below.
#[inline(never)] fn waste() { fill(100); }
fn fill(n: u32) { let mut a = [0x7171717171717171u64; 16]; std::hint::black_box(&mut a); if n > 0 { fill(n - 1); } std::hint::black_box(&a); }
fn run<F: Future<Output = u64>>(f: F) {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    for i in 0..20 { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { println!("{i}: {x}"); return; } waste(); }
    println!("not ready");
}
fn main() { all(); gives(); }
