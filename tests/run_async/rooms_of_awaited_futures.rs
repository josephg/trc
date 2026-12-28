// A future that has been awaited is gone, and its room is there for the next one. But what somebody still refers to,
// or what is dropped later, must keep its own.
use std::future::Future;
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};
struct Once(bool);
impl Future for Once {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) { Poll::Ready(()) } else { Poll::Pending }
    }
}
fn run<F: Future>(f: F) -> F::Output {
    let (mut f, mut cx) = (pin!(f), Context::from_waker(Waker::noop()));
    loop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut cx) { return r; }
    }
}
struct Loud(&'static str, [u8; 40]);
impl Loud { fn sum(&self) -> u32 { self.1.iter().map(|x| *x as u32).sum() } }
impl Drop for Loud { fn drop(&mut self) { println!("drop {} {}", self.0, self.sum()); } }
fn loud(name: &'static str, n: u8) -> Loud { Loud(name, [n; 40]) }
async fn fill(n: u8) -> u32 { let a = [n; 60]; Once(false).await; a.iter().map(|x| *x as u32).sum() }
async fn look(l: &Loud) -> u32 { Once(false).await; let n = l.sum(); Once(false).await; n + l.sum() }
fn two(n: u8) -> (impl Future<Output = u32>, [u8; 50]) { (fill(n), [n; 50]) }
fn sum(a: &[u8]) -> u32 { a.iter().map(|x| *x as u32).sum() }

async fn conditions(n: u8) -> u32 {
    let mut r = 0;
    if fill(n).await == 60 && fill(n + 1).await == 120 && look(&loud("condition", n)).await != 0 { r += fill(3).await; }
    std::hint::black_box(fill(n).await == 1 || fill(n + 1).await == 2);
    while fill(n).await + r < 2000 { r += fill(9).await; if fill(n).await == 0 { continue; } if r > 1700 { break; } }
    r + fill(5).await
}
// The temporaries of the first operand live as long as the statement.
async fn borrowed(n: u8) -> u32 {
    let mut r = 0;
    r += look(&loud("first", n)).await + fill(n).await + look(&loud("second", n + 1)).await + fill(n).await;
    match (look(&loud("scrutinee", n)).await, fill(n).await) { (a, b) => { r += a + b + fill(1).await; } }
    r
}
// The first arm takes the future out of a pair, and the others refer to the rest of the same pair.
async fn arms(n: u8, which: u8) -> u32 {
    let mut r = 0;
    match two(n) {
        (f, ref rest) if which == 0 => { r += f.await; r += fill(7).await; r += sum(rest); Once(false).await; r += sum(rest); }
        (_, ref rest) if which == 1 => { r += fill(7).await; r += sum(rest); r += fill(8).await + sum(rest); }
        (f, rest) => { let p = &rest; r += f.await + fill(7).await; r += sum(p); }
    }
    let after = match two(n) { (f, ref rest) => { let a = f.await; let b = fill(6).await; a + b + sum(rest) } };
    r + after + fill(2).await
}
// One arm takes the whole future, and another refers to it.
async fn whole(n: u8, which: bool) -> u32 {
    let mut r = 0;
    match Box::pin(fill(n)) { f if which => { r += f.await; } ref mut f => { r += fill(4).await; r += f.as_mut().await; r += fill(4).await; } }
    match fill(n) { f if which => { r += f.await; } f => { let mut f = pin!(f); r += fill(4).await; r += f.as_mut().await; } }
    r + fill(1).await
}
// A pinned future that is awaited by reference is there for longer.
async fn pinned(n: u8) -> u32 {
    let mut f = pin!(fill(n));
    let mut r = 0;
    std::future::poll_fn(|cx| { let _ = f.as_mut().poll(cx); Poll::Ready(()) }).await;
    if fill(n).await == 60 { r += f.as_mut().await; r += fill(2).await; }
    r
}
async fn kept_inside(n: u8) -> u32 {
    let mut r = 0;
    { let l = loud("inner", n); let p = &l; r += fill(n).await; { let k = loud("innermost", 2); r += look(&k).await + look(p).await; } r += fill(2).await + p.sum(); }
    if fill(n).await == 60 { let l = loud("then", 3); r += look(&l).await; } else { let l = loud("else", 4); r += look(&l).await + fill(3).await; }
    for i in 0..3 { let l = loud("turn", i); if fill(i).await == 60 { continue; } r += look(&l).await; if i == 2 { return r; } }
    r
}
async fn both(n: u8) -> u32 {
    let (mut a, mut b) = (pin!(fill(n)), pin!(async { fill(n + 1).await + look(&loud("both", n)).await }));
    let (mut x, mut y) = (None, None);
    std::future::poll_fn(|cx| {
        if x.is_none() { if let Poll::Ready(r) = a.as_mut().poll(cx) { x = Some(r); } }
        if y.is_none() { if let Poll::Ready(r) = b.as_mut().poll(cx) { y = Some(r); } }
        if x.is_some() && y.is_some() { Poll::Ready(()) } else { Poll::Pending }
    }).await;
    if fill(1).await == 60 && fill(2).await == 120 { return x.unwrap() + y.unwrap() + fill(1).await; }
    0
}
fn dropped_early(turns: usize) {
    let (mut f, mut cx) = (Box::pin(async { borrowed(1).await + kept_inside(1).await }), Context::from_waker(Waker::noop()));
    for _ in 0..turns { if f.as_mut().poll(&mut cx).is_ready() { break; } }
    println!("dropped after {turns}");
}
fn main() {
    println!("{} {}", run(conditions(1)), run(conditions(2)));
    println!("{}", run(borrowed(3)));
    println!("{} {} {}", run(arms(3, 0)), run(arms(3, 1)), run(arms(3, 2)));
    println!("{} {}", run(whole(3, true)), run(whole(3, false)));
    println!("{} {}", run(pinned(1)), run(kept_inside(1)));
    println!("{} {}", run(kept_inside(2)), run(both(4)));
    for turns in 0..24 { dropped_early(turns); }
}
