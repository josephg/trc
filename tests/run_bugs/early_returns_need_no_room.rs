// flags: -A warnings
// `?` and `return` make the value where the fn returns it. Each had a temporary of its own for the whole result, so a
// derived `visit_map` with a hundred fields took 1.8 MB of stack (starship), and a future with sixty `.await?` 4 MB.
use std::cell::Cell;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

thread_local!(static LOWEST: Cell<usize> = const { Cell::new(usize::MAX) });

#[inline(never)]
fn here() -> usize {
    let x = 0u8;
    std::hint::black_box(&x) as *const u8 as usize
}
#[inline(never)]
fn next(k: u64) -> Result<u64, String> {
    LOWEST.with(|l| l.set(l.get().min(here())));
    if k == 99 {
        Err("no more".to_string())
    } else {
        Ok(k)
    }
}
async fn later(k: u64) -> Result<u64, String> {
    next(k)
}

struct Large {
    numbers: [u64; 1000],
    name: String,
}
fn large(n: u64) -> Large {
    Large { numbers: [n; 1000], name: n.to_string() }
}

macro_rules! ten_times {
    ($($e:tt)*) => { $($e)* $($e)* $($e)* $($e)* $($e)* $($e)* $($e)* $($e)* $($e)* $($e)* };
}
fn questions(k: u64) -> Result<Large, String> {
    let mut n = 0;
    ten_times!(n += next(k)?; n += next(k)?; n += next(k)?;);
    Ok(large(n))
}
fn returns(k: u64) -> Result<Large, String> {
    let mut n = 0;
    ten_times!(match next(k) { Ok(v) => n += v, Err(e) => return Err(e) }; n += next(k)?;);
    Ok(large(n))
}
async fn waits(k: u64) -> Result<Large, String> {
    let mut n = 0;
    ten_times!(n += later(k).await?; n += next(k)?; n += later(k).await?;);
    Ok(large(n))
}
async fn arms(k: u64) -> Result<Large, String> {
    let mut n = 0;
    ten_times!(match later(k).await { Ok(v) => n += v, Err(e) => return Err(e) }; n += later(k).await?;);
    Ok(large(n))
}
async fn of_any<T>(k: u64, make: fn(u64) -> T) -> Result<T, String> {
    let mut n = 0;
    ten_times!(n += later(k).await?; n += next(k)?; n += later(k).await?;);
    Ok(make(n))
}

fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    loop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return r;
        }
    }
}
#[inline(never)]
fn check(what: &str, sum: u64, f: impl Fn(u64) -> Result<Large, String>) {
    LOWEST.with(|l| l.set(usize::MAX));
    let top = here();
    let made = f(2).ok().unwrap();
    assert!(made.numbers.iter().all(|n| *n == sum) && made.name == sum.to_string(), "{what}");
    assert_eq!(f(99).err().unwrap(), "no more", "{what}");
    let deep = top - LOWEST.with(|l| l.get());
    assert!(deep < 24 * size_of::<Large>(), "{what}: {deep} bytes of stack");
}

/// What is half made when a `?` returns is dropped, and once.
struct Loud<'a>(&'a Cell<u32>, u32);
impl Drop for Loud<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() * 10 + self.1);
    }
}
fn half<'a>(c: &'a Cell<u32>, k: u64) -> Result<(Loud<'a>, u64, Loud<'a>), String> {
    return Ok((Loud(c, 1), next(k)?, Loud(c, 2)));
}
async fn half_later<'a>(c: &'a Cell<u32>, k: u64) -> Result<(Loud<'a>, u64, Loud<'a>), String> {
    if k == 98 {
        return Ok((Loud(c, 1), next(99)?, Loud(c, 2)));
    }
    return Ok((Loud(c, 1), later(k).await?, Loud(c, 2)));
}

fn main() {
    check("?", 60, questions);
    check("return", 40, returns);
    check("a closure", 20, |k| {
        let mut n = 0;
        ten_times!(n += next(k)?;);
        Ok(large(n))
    });
    check("await", 60, |k| block_on(waits(k)));
    check("return of a future", 40, |k| block_on(arms(k)));
    check("a type parameter", 60, |k| block_on(of_any(k, large)));

    let c = Cell::new(0);
    drop(half(&c, 5));
    assert_eq!(c.replace(0), 12);
    assert!(half(&c, 99).is_err());
    assert_eq!(c.replace(0), 1);
    drop(block_on(half_later(&c, 5)));
    assert_eq!(c.replace(0), 12);
    for k in [98, 99] {
        assert!(block_on(half_later(&c, k)).is_err());
        assert_eq!(c.replace(0), 1);
    }
}
