// Tier 1: closures by ref / mut ref / move, Fn* bounds, fn items and fn pointers.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}

#[derive(Clone, Copy)]
enum Maybe<T> {
    Nothing,
    Just(T),
}
impl<T> Maybe<T> {
    fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Maybe<U> {
        match self {
            Maybe::Just(x) => Maybe::Just(f(x)),
            Maybe::Nothing => Maybe::Nothing,
        }
    }
    fn unwrap_or_else<F>(self, f: F) -> T
    where
        F: FnOnce() -> T,
    {
        match self {
            Maybe::Just(x) => x,
            Maybe::Nothing => f(),
        }
    }
}

fn each<F: FnMut(usize, &i64)>(xs: &[i64], mut f: F) {
    for i in 0..xs.len() {
        f(i, &xs[i]);
    }
}
fn twice<F: Fn(i64) -> i64>(f: F, x: i64) -> i64 {
    f(f(x))
}
fn by_ref<F: Fn(i64) -> i64>(f: &F) -> i64 {
    f(1) + (*f)(2)
}
fn compose<A, B, C, F: Fn(A) -> B, G: Fn(B) -> C>(f: F, g: G, a: A) -> C {
    g(f(a))
}
fn dbl(x: i64) -> i64 {
    x * 2
}
fn pick(which: bool) -> fn(i64) -> i64 {
    if which { dbl } else { |x| x - 1 }
}

struct Holder<F> {
    f: F,
    calls: u32,
}
impl<F: FnMut() -> i64> Holder<F> {
    fn call(&mut self) -> i64 {
        self.calls += 1;
        (self.f)()
    }
}

fn main() {
    let k = 10;
    let add = |x| x + k;
    p(add(5));
    p(twice(add, 1)); // capture by reference: closure is Copy
    p(twice(dbl, 3));
    p(by_ref(&add));
    p(compose(|x: u8| x as i64 + 1, |y| y > 5, 5) as i64);
    nl();

    let mut sum = 0;
    let mut last = 0;
    each(&[3, 4, 5], |i, x| {
        sum += *x * (i as i64);
        last = i;
    });
    p(sum);
    p(last as i64);
    let mut n = 1;
    let mut grow = || {
        n *= 3;
        n
    };
    grow();
    grow();
    p(n);
    nl();

    let mut state = 5;
    let mut h = Holder {
        f: move || {
            state += 1;
            state
        },
        calls: 0,
    };
    h.call();
    p(h.call());
    p(state); // the closure owns a copy
    p(h.calls as i64);
    nl();

    p(Maybe::Just(4u8).map(|x| x as i64 * k).map(|y| y + 2).unwrap_or_else(|| 0));
    p(Maybe::Nothing.map(|x: i64| x * k).unwrap_or_else(|| k + 7));
    p(pick(true)(8));
    p(pick(false)(8));
    let r = (|a: i64, b: i64| -> i64 {
        if a > b {
            return a; // returns from the closure
        }
        b
    })(3, 9);
    p(r);
    nl();
}
