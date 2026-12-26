// flags: -A warnings
// Shapes in which one value of a coroutine's frame is copied into another: `?`, `let .. else`, `if let`, an
// assignment in a loop, two futures polled in turn, a swap, `break` with a value. With results of many sizes, and
// dropped at each `.await`. See also `await_in_an_arm`.
use std::{
    cell::Cell,
    future::Future,
    pin::{pin, Pin},
    task::*,
};
struct Y<T>(u8, Option<T>);
impl<T> Unpin for Y<T> {}
impl<T> Future for Y<T> {
    type Output = T;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> {
        if self.0 == 0 {
            return Poll::Ready(self.1.take().unwrap());
        }
        self.0 -= 1;
        Poll::Pending
    }
}
fn y<T>(x: T) -> Y<T> {
    Y(1, Some(x))
}
thread_local!(static LIVE: Cell<i32> = Cell::new(0));
#[derive(PartialEq, Debug)]
struct N<const K: usize>([u64; K]);
impl<const K: usize> N<K> {
    fn new(s: u64) -> Self {
        LIVE.with(|l| l.set(l.get() + 1));
        N(std::array::from_fn(|i| s + i as u64))
    }
    fn ok(&self, s: u64) {
        for i in 0..K {
            assert_eq!(self.0[i], s + i as u64, "{K} {i}")
        }
    }
}
impl<const K: usize> Drop for N<K> {
    fn drop(&mut self) {
        LIVE.with(|l| l.set(l.get() - 1));
        for i in 1..K {
            assert_eq!(self.0[i], self.0[0] + i as u64, "dropped {K} {i}")
        }
    }
}
type R<const K: usize> = Result<N<K>, String>;
async fn next<const A: usize, const B: usize>(a: N<A>, s: u64) -> R<B> {
    y(()).await;
    a.ok(1);
    if s == 99 {
        Err("x".into())
    } else {
        Ok(N::new(s))
    }
}
async fn quest<const A: usize, const B: usize>(r: R<A>, s: u64) -> R<B> {
    let b: N<B> = next::<A, B>(y(r).await?, s).await?;
    b.ok(s);
    Ok(b)
}
async fn letelse<const A: usize, const B: usize>(r: R<A>, s: u64) -> R<B> {
    let Ok(a) = y(r).await else { return Err("e".into()) };
    let Ok(b) = next::<A, B>(a, s).await else {
        return y(Err("f".into())).await;
    };
    Ok(b)
}
async fn iflet<const A: usize, const B: usize>(r: R<A>, s: u64) -> R<B> {
    if let Ok(a) = y(r).await {
        next::<A, B>(a, s).await
    } else if s == 3 {
        y(Ok(N::new(3))).await
    } else {
        Err("g".into())
    }
}
async fn assign<const A: usize, const B: usize>(r: R<A>, s: u64) -> R<B> {
    let mut b: R<B> = Err("h".into());
    for k in 0..3 {
        let t = y(N::<A>::new(1)).await;
        let u = next::<A, B>(t, s).await;
        if k > 0 {
            b = u;
        }
    }
    if let Ok(a) = r {
        b = next(a, s).await;
    }
    b
}
async fn chosen<const A: usize, const B: usize>(r: R<A>, s: u64) -> R<B> {
    let mut f = pin!(async { next::<A, B>(y(r).await?, s).await });
    let mut g = pin!(async {
        y(()).await;
        y(()).await;
        y(N::<A>::new(1)).await
    });
    let mut got = None;
    let mut out = None;
    while out.is_none() {
        std::future::poll_fn(|cx| {
            if got.is_none() {
                if let Poll::Ready(v) = g.as_mut().poll(cx) {
                    got = Some(v);
                    return Poll::Ready(());
                }
            }
            if let Poll::Ready(v) = f.as_mut().poll(cx) {
                out = Some(v);
                return Poll::Ready(());
            }
            Poll::Pending
        })
        .await;
    }
    if let Some(g) = got {
        g.ok(1);
    }
    out.unwrap()
}
async fn swapped<const A: usize, const B: usize>(r: R<A>, s: u64) -> R<B> {
    let mut p: (R<B>, R<B>) = (y(Ok(N::new(s))).await, y(Err("z".into())).await);
    std::mem::swap(&mut p.0, &mut p.1);
    let (a, b) = p;
    y(()).await;
    drop(y(r).await);
    match a {
        Ok(a) => Ok(a),
        Err(_) => match y(b).await {
            Ok(v) => {
                let w = v;
                Ok(w)
            }
            Err(e) => Err(e),
        },
    }
}
async fn looped<const A: usize, const B: usize>(r: R<A>, s: u64) -> R<B> {
    let mut r = Some(r);
    let v = loop {
        match r.take() {
            Some(Ok(a)) => {
                break match next::<A, B>(a, s).await {
                    Ok(v) => Ok(v),
                    Err(e) => Err(e),
                }
            }
            Some(Err(e)) => {
                r = Some(if e == "again" {
                    Ok(N::new(1))
                } else {
                    y(Err("again".to_string())).await
                })
            }
            None => break y(Err("none".into())).await,
        }
    };
    v
}
fn run<F: Future>(f: F, stop: u32) -> Option<F::Output> {
    let mut f = pin!(f);
    let mut c = Context::from_waker(Waker::noop());
    for _ in 0..stop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut c) {
            return Some(r);
        }
    }
    None
}
fn all<const A: usize, const B: usize>() {
    macro_rules! t { ($($f:ident)*) => { $( for stop in [1, 2, 3, 4, 5,
        99] { for s in [3, 99] { for ok in [true, false] {
        let r = if ok { Ok(N::new(1)) } else { Err("bad".to_string()) };
        if let Some(Ok(v)) = run($f::<A, B>(r, s), stop) {
            v.ok(s);
        } else if stop == 99 && s == 3 && ok {
            panic!("{} {A} {B}", stringify!($f));
        }
        assert_eq!(LIVE.with(|l| l.get()), 0, "{} {A} {B}", stringify!($f));
    } } } )* } }
    t!(quest letelse iflet assign chosen swapped looped);
}
fn row<const A: usize>() {
    all::<A, 1>();
    all::<A, 3>();
    all::<A, 9>();
    all::<A, 33>();
}
fn main() {
    row::<1>();
    row::<4>();
    row::<15>();
    row::<44>();
}
