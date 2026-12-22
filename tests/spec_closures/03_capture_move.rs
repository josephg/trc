// SPEC 11.4. `move` copies or moves every captured variable; without it, only variables that the body moves.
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

struct Big {
    v: [i64; 4],
}
#[derive(Clone, Copy)]
struct C(i64);
fn eat(b: Big) -> i64 {
    b.v[0] + b.v[3]
}
fn once<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}
fn addr<T>(t: &T) -> *const T {
    t
}
fn counter(start: i64) -> i64 {
    let mut n = start;
    let mut next = move || {
        n += 1;
        n
    };
    next();
    next();
    // The closure has its own `n`.
    next() * 100 + n
}
fn main() {
    let mut x = 1i64;
    let f = move || x * 10;
    x = 2;
    p(f());
    p(x);
    let g = move || addr(&x);
    p((g() == addr(&x)) as i64);
    p(counter(4));
    nl();
    // Not `move`, but the body moves `b`.
    let b = Big { v: [1, 2, 3, 4] };
    let f = || eat(b);
    p(f());
    let b = Big { v: [5, 6, 7, 8] };
    let f = || {
        let c = b;
        c.v[1]
    };
    p(once(f));
    let b = Big { v: [9, 0, 0, 1] };
    p(once(|| b).v[0]);
    // Returned, so moved out of its frame.
    let b = Big { v: [9, 0, 0, 1] };
    let f = move || b.v[0] + b.v[3];
    p(f());
    p(f());
    nl();
    // A copy type used by value is not moved: the closure sees a shared reference.
    let c = C(3);
    let f = || {
        let d = c;
        d.0
    };
    p(f() + c.0);
    // `move` of a reference copies the reference, not what it refers to.
    let mut y = 5i64;
    let r = &y;
    let f = move || *r;
    p(f() + *r);
    let r = &mut y;
    let mut f = move || {
        *r += 1;
        *r
    };
    f();
    p(f());
    p(y);
    // Unused and shadowed variables in a `move` closure.
    let a = 1;
    let f = move |b: i64| {
        let a = a + b;
        a * a
    };
    p(f(2));
    p(a);
    nl();
}
