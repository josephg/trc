// edition: 2024
// `Option<&dyn ..>` as an argument, made by a `match` in the frame of a coroutine: only its first word was loaded, the
// second one was read through a register that nobody had set. Here with values of all shapes, as arguments, receivers,
// results and fields.
use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

trait Size {
    fn size(&self) -> u64;
}
impl Size for u8 {
    fn size(&self) -> u64 {
        *self as u64 + 10
    }
}
impl Size for u64 {
    fn size(&self) -> u64 {
        *self + 1000
    }
}
static TWO: [&(dyn Size + Sync); 3] = [&5u8, &6u64, &7u8];
#[derive(Clone, Copy)]
struct Two {
    a: u64,
    b: u64,
}
fn double(n: u64) -> u64 {
    n * 2
}
struct Holder<T> {
    before: u32,
    value: T,
}
trait Shape: Sized {
    fn total(self) -> u64;
    #[inline(never)]
    fn with(self, by: u64, other: Self) -> u64 {
        self.total() * by + other.total()
    }
    #[inline(never)]
    fn same(self) -> Self {
        self
    }
}
/// Ready the second time.
struct Later(bool);
impl Future for Later {
    type Output = ();
    fn poll(mut self: std::pin::Pin<&mut Self>, _: &mut Context) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) { Poll::Ready(()) } else { Poll::Pending }
    }
}
async fn later<T>(x: T) -> T {
    Later(false).await;
    x
}
fn finish<T>(f: impl Future<Output = T>) -> T {
    let mut f = pin!(f);
    loop {
        if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return x;
        }
    }
}

#[inline(never)]
fn pick(n: u64) -> Option<u64> {
    (n < 2).then_some(n + 1)
}
/// For a type: a fn that takes it between others, and a coroutine with a loop that makes values of it and passes them on.
macro_rules! shape {
    ($take:ident, $name:ident, $t:ty, |$n:ident| $some:expr, $none:expr, |$x:ident| $total:expr) => {
        impl Shape for $t {
            fn total(self) -> u64 {
                let $x = self;
                $total
            }
        }
        #[inline(never)]
        fn $take(before: u64, x: $t, after: u64) -> u64 {
            before * 3 + x.total() + after
        }
        async fn $name(end: u64) -> u64 {
            let mut sum = 0;
            let mut n = 0;
            loop {
                let by = &mut sum;
                *by += $take(n, match pick(n) { Some($n) => $some, None => $none }, 7);
                *by += <$t>::with(
                    if let Some($n) = pick(n) { $some } else { $none },
                    3,
                    match pick(n) { Some($n) => $some, None => $none },
                );
                let made = <$t>::same(match pick(n) { Some($n) => $some, None => $none });
                let held: Holder<$t> = Holder {
                    before: 5,
                    value: match pick(n) { Some($n) => $some, None => $none },
                };
                *by += later(n).await;
                *by += made.total() + held.before as u64;
                let back = later::<$t>(match pick(n) { Some($n) => $some, None => $none }).await;
                *by += $take(1, back, 2) + $take(2, held.value, 3);
                n += 1;
                if n > end {
                    return sum;
                }
            }
        }
    };
}
shape!(take_slice, slice, &'static [u8], |n| &[1u8, 2, 3][n as usize..], &[], |x| x.iter().map(|y| *y as u64).sum::<u64>() + x.len() as u64);
shape!(take_text, text, &'static str, |n| &"abcdef"[n as usize..], "", |x| x.len() as u64);
shape!(take_object, object, &'static dyn Size, |n| TWO[n as usize], &0u8, |x| x.size());
shape!(take_opt_slice, opt_slice, Option<&'static [u8]>, |n| Some(&[7u8, 8, 9][n as usize..]), None, |x| x.map_or(50, |y| y.len() as u64 + y[0] as u64));
shape!(take_opt_dyn, opt_dyn, Option<&'static dyn Size>, |n| Some(TWO[n as usize]), None, |x| x.map_or(60, |y| y.size()));
shape!(take_wide, wide, u128, |n| (1u128 << 90) + n as u128, 3, |x| (x >> 64) as u64 + x as u64);
shape!(take_opt_wide, opt_wide, Option<u128>, |n| Some((1u128 << 90) + n as u128), None, |x| x.map_or(70, |y| (y >> 64) as u64 + y as u64));
shape!(take_pair, pair, (u64, u32), |n| (n * 1000, 5), (1, 2), |x| x.0 + x.1 as u64);
shape!(take_record, record, Two, |n| Two { a: n + 100, b: 7 }, Two { a: 1, b: 9 }, |x| x.a * 10 + x.b);
shape!(take_floats, floats, (f64, f64), |n| (n as f64 * 1.5, 2.0), (0.5, 0.5), |x| (x.0 * 100.0 + x.1) as u64);
shape!(take_three, three, [u64; 3], |n| [n, 20, 300], [1; 3], |x| x[0] + x[1] + x[2]);
shape!(take_boxed, boxed, Box<dyn Size>, |n| Box::new(n * 3), Box::new(1u8), |x| x.size());
shape!(take_opt_boxed, opt_boxed, Option<Box<dyn Size>>, |n| Some(Box::new(n * 3)), None, |x| x.map_or(80, |y| y.size()));
shape!(take_name, name, String, |n| "x".repeat(n as usize), String::new(), |x| x.len() as u64);
shape!(take_function, function, (fn(u64) -> u64, u64), |n| (double as fn(u64) -> u64, n), (double as fn(u64) -> u64, 90), |x| (x.0)(x.1));
shape!(take_one, one, u64, |n| n * 11, 4, |x| x);
shape!(take_small, small, (u8, u16), |n| (n as u8, 300), (1, 1), |x| x.0 as u64 + x.1 as u64);
fn main() {
    println!("slice {}", finish(slice(3)));
    println!("text {}", finish(text(3)));
    println!("object {}", finish(object(3)));
    println!("opt_slice {}", finish(opt_slice(3)));
    println!("opt_dyn {}", finish(opt_dyn(3)));
    println!("wide {}", finish(wide(3)));
    println!("opt_wide {}", finish(opt_wide(3)));
    println!("pair {}", finish(pair(3)));
    println!("record {}", finish(record(3)));
    println!("floats {}", finish(floats(3)));
    println!("three {}", finish(three(3)));
    println!("boxed {}", finish(boxed(3)));
    println!("opt_boxed {}", finish(opt_boxed(3)));
    println!("name {}", finish(name(3)));
    println!("function {}", finish(function(3)));
    println!("one {}", finish(one(3)));
    println!("small {}", finish(small(3)));
}
