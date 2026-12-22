// Closures passed to generic fns and methods.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        num((n as u64).wrapping_neg());
    } else {
        num(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
#[derive(Clone, Copy)]
enum Opt<T> {
    None,
    Some(T),
}
use Opt::{None, Some};
impl<T> Opt<T> {
    fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Opt<U> {
        match self {
            Some(x) => Some(f(x)),
            None => None,
        }
    }
    fn and_then<U, F>(self, f: F) -> Opt<U>
    where
        F: FnOnce(T) -> Opt<U>,
    {
        match self {
            Some(x) => f(x),
            None => None,
        }
    }
    fn or_else(self, f: impl_free::Dummy) -> Self {
        let _ = f;
        self
    }
    fn get_or<F: FnOnce() -> T>(self, f: F) -> T {
        match self {
            Some(x) => x,
            None => f(),
        }
    }
    fn is_and(&self, mut f: fn(&T) -> bool) -> bool {
        let g = &mut f;
        match self {
            Some(x) => g(x),
            None => false,
        }
    }
}
mod impl_free {
    pub struct Dummy;
}
fn fold<T: Copy, A, F: Fn(A, T) -> A>(xs: &[T], a: A, f: F) -> A {
    let mut a = a;
    for i in 0..xs.len() {
        a = f(a, xs[i]);
    }
    a
}
fn sort_by<T: Copy, F: FnMut(&T, &T) -> bool>(xs: &mut [T], mut less: F) {
    for i in 1..xs.len() {
        let mut j = i;
        while j > 0 && less(&xs[j], &xs[j - 1]) {
            let t = xs[j];
            xs[j] = xs[j - 1];
            xs[j - 1] = t;
            j -= 1;
        }
    }
}
fn compose<A, B, C, F: Fn(A) -> B, G: Fn(B) -> C>(f: F, g: G, a: A) -> C {
    g(f(a))
}
fn by_ref<F: Fn(i64) -> i64>(f: &F, x: i64) -> i64 {
    f(x) + apply(f, x) + apply(&f, x)
}
fn apply<F: Fn(i64) -> i64>(f: F, x: i64) -> i64 {
    f(x)
}
fn thrice<F>(f: &mut F)
where
    F: FnMut() -> i64,
{
    p(f());
    p(call_mut(&mut *f));
    p(call_mut(f));
}
fn call_mut<R, F: FnMut() -> R>(mut f: F) -> R {
    f()
}
fn once<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}
struct Acc<F> {
    f: F,
    n: i64,
}
impl<F: FnMut(i64) -> i64> Acc<F> {
    fn new(f: F) -> Self {
        Acc { f, n: 0 }
    }
    fn go(&mut self, x: i64) -> &mut Self {
        self.n += (self.f)(x);
        self
    }
}
fn main() {
    let k = 3;
    p(Some(4).map(|x| x * k).get_or(|| 0) as i64);
    p(None.map(|x: i32| x * k).get_or(|| -1) as i64);
    p(Some(2u8).map(|x| [x as i64; 3]).map(|a| a[0] + a[2]).get_or(|| 9));
    p(Some(1).and_then(|x| if x > 5 { Some(x) } else { None }).get_or(|| 50));
    p(Some(5).or_else(impl_free::Dummy).is_and(|x| *x == 5) as i64);
    nl();
    let xs = [5i64, 1, 4, 2, 3];
    p(fold(&xs, 0, |a, x| a + x));
    p(fold(&xs, 1, |a, x| a * x));
    p(fold(&xs, (0, 100), |(lo, hi), x| (if x > lo { x } else { lo }, if x < hi { x } else { hi })).1);
    p(fold(&xs, 0u8, |a, x| a + x as u8) as i64);
    let mut ys = xs;
    let mut n = 0;
    sort_by(&mut ys, |a, b| {
        n += 1;
        *a < *b
    });
    p(ys[0] * 10000 + ys[1] * 1000 + ys[2] * 100 + ys[3] * 10 + ys[4]);
    sort_by(&mut ys, |&a, &b| b < a);
    p(ys[0]);
    p(n);
    nl();
    p(compose(|x: i32| x as i64 * 2, |y| y + 1, 20));
    p(compose(|x| x + 1, |y| (y, y), 1u16).1 as i64);
    p(by_ref(&|x| x * k as i64, 5));
    let mut c = 0;
    thrice(&mut || {
        c += 1;
        c
    });
    p(c);
    p(once(|| c + 1));
    p(once(move || c + 2));
    nl();
    let mut total = 0;
    let mut a = Acc::new(|x| {
        total += x;
        total
    });
    a.go(1).go(2).go(3);
    p(a.n);
    p(total);
    let mut b = Acc { f: |x: i64| x * x, n: 1 };
    p(b.go(9).n);
    nl();
}
