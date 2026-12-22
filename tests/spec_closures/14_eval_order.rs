// SPEC 11.4 and 8.1. The callee is evaluated before the arguments; captures when the closure expression is
// evaluated.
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

fn say(n: i64) -> i64 {
    p(n);
    n
}
fn mk(n: i64) -> fn(i64, i64) -> i64 {
    p(n);
    if n > 5 {
        |a, b| a - b
    } else {
        |a, b| a + b
    }
}
struct H<F> {
    f: F,
}
fn hold<F: Fn(i64) -> i64>(n: i64, f: F) -> H<F> {
    p(n);
    H { f }
}
fn two<F: FnMut() -> i64, G: FnMut() -> i64>(mut f: F, mut g: G) -> i64 {
    let a = g();
    let b = f();
    a * 10 + b + g()
}
fn main() {
    let f = |a: i64, b: i64, c: i64| {
        p(-1);
        a * 100 + b * 10 + c
    };
    p(f(say(1), say(2), say(3)));
    nl();
    p(mk(4)(say(5), say(6)));
    p(mk(7)(say(8), mk(1)(say(2), say(3))));
    p((hold(9, |x| say(x) + 1).f)(say(2)));
    p({
        p(0);
        f
    }(1, say(2), 3));
    nl();
    // Making a closure runs nothing.
    let mut x = 1;
    let g = || say(77);
    p(x);
    p(g() + g());
    // A `move` closure keeps the value of the moment; a borrowing one sees changes made through it.
    let early = move || x;
    x = 2;
    let late = || x;
    p(early() * 10 + late());
    // An operand's value is read before the closure changes the variable.
    let mut y = 5;
    let r = y
        + (|| {
            y = 50;
            1
        })();
    p(r);
    p(y);
    let r = (|| {
        y += 1;
        y
    })() + y;
    p(r);
    nl();
    let mut n = 0;
    let mut next = || {
        n += 1;
        n
    };
    let t = [next(), next(), next()];
    p(t[0] * 100 + t[1] * 10 + t[2]);
    let r = next() * 100 + next() * next();
    p(r);
    let mut a = [0i64; 8];
    // Right-hand side first, then the index.
    let mut i = 0usize;
    let mut idx = |d: usize| {
        i = i * 2 + d;
        i
    };
    a[idx(1)] = idx(2) as i64;
    p(a[5]);
    p(two(|| say(1), || say(2)));
    let sh = |b: bool| {
        p(b as i64);
        b
    };
    p((sh(false) && sh(true) || sh(true)) as i64);
    nl();
}
