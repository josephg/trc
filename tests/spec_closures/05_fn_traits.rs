// SPEC 11.4. Which of Fn, FnMut and FnOnce a closure implements, and the weaker bounds it satisfies too.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}

struct Nc(i64);
fn by_fn<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1) + f(2)
}
fn by_mut<F: FnMut(i64) -> i64>(mut f: F) -> i64 {
    f(1) + f(2)
}
fn by_once<F: FnOnce(i64) -> i64>(f: F) -> i64 {
    f(3)
}
// A stronger bound is enough for a weaker one.
fn down<F: Fn(i64) -> i64 + Copy>(f: F) -> i64 {
    by_fn(f) * 10000 + by_mut(f) * 100 + by_once(f)
}
fn mid<F: FnMut(i64) -> i64>(f: F) -> i64 {
    by_once(f)
}
// `&F` is Fn, `&mut F` is FnMut.
fn lend<F: Fn(i64) -> i64>(f: &F) -> i64 {
    by_fn(f) + by_mut(f) + by_once(f)
}
fn lend_mut<F: FnMut(i64) -> i64>(f: &mut F) -> i64 {
    let a = by_mut(&mut *f);
    let b = by_once(&mut *f);
    a * 100 + b + f(0)
}
fn both<F>(f: F) -> i64
where
    F: FnOnce(i64) -> i64,
{
    f(4)
}
fn take(n: Nc) -> i64 {
    n.0
}
fn main() {
    let k = 5;
    let f = |x: i64| x * k;
    p(by_fn(f));
    p(by_mut(f));
    p(by_once(f));
    p(down(f));
    p(lend(&f));
    p(both(f));
    nl();
    let mut n = 0;
    let mut g = |x: i64| {
        n += x;
        n
    };
    p(by_mut(&mut g));
    p(lend_mut(&mut g));
    p(by_once(&mut g));
    p(by_mut(g));
    p(n);
    p(mid(|x| {
        n -= x;
        n
    }));
    p(n);
    nl();
    let c = Nc(7);
    p(by_once(|x| x + take(c)));
    let c = Nc(8);
    p(both(move |x| x * take(c)));
    // Reading a captured value that is not Copy leaves a closure Fn, also with `move`.
    let c = Nc(9);
    p(by_fn(move |x| x + c.0));
    // Mutating its own copy makes it FnMut.
    let mut own = 1;
    p(by_mut(move |x| {
        own = own * 3 + x;
        own
    }));
    p(own);
    nl();
}
