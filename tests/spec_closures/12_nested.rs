// SPEC 11.4. Closures in closures: what the inner one captures, the outer one captures too, in the mode it
// needs.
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
fn call<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}
fn ap<F: Fn(i64) -> i64>(f: F, x: i64) -> i64 {
    f(x)
}
fn size<T>(_: &T) -> i64 {
    core::mem::size_of::<T>() as i64
}
fn eat(n: Nc) -> i64 {
    n.0
}
fn main() {
    let a = 2;
    let b = 3;
    // By reference through two and three levels.
    let f = |x: i64| {
        let g = |y: i64| {
            let h = |z: i64| x * 100 + y * 10 + z + a;
            h(1) + b
        };
        g(4) + g(5)
    };
    p(f(6));
    p(f(0) + a);
    p(size(&f));
    // By unique reference.
    let mut n = 0i64;
    let mut outer = |d: i64| {
        let mut inner = || {
            n += d;
            n
        };
        inner();
        inner()
    };
    outer(1);
    p(outer(10));
    p(size(&outer));
    p(n);
    // Moved by the inner one, so moved by both.
    let c = Nc(7);
    let f = || {
        let g = || eat(c);
        g() + 1
    };
    p(size(&f));
    p(f());
    nl();
    // `move` inside only: the outer closure holds a reference to a Copy variable, the inner one a copy.
    let mut k = 5i64;
    let f = || {
        let mut g = move || {
            k += 1;
            k
        };
        g() * 10 + g()
    };
    p(f());
    p(f());
    p(k);
    // `move` outside only.
    let mut f = move || {
        let mut g = || k += 1;
        g();
        g();
        k
    };
    p(f());
    p(f());
    p(k);
    k = 0;
    p(k);
    nl();
    // Closures that return closures.
    let add = |x: i64| move |y: i64| x * 10 + y;
    p(add(1)(2));
    let add3 = |x: i64| move |y: i64| move |z: i64| (x * 10 + y) * 10 + z;
    p(add3(1)(2)(3));
    let part = add3(4)(5);
    p(part(6) + part(7));
    // Closures as arguments of closures.
    p(ap(|x| ap(|y| ap(|z| x + y * z, y + 1), x + 1), 2));
    let on = |f: fn(i64) -> i64, x| f(f(x));
    p(on(|x| x * 3, 2));
    p(call(|| call(|| call(|| a * b))));
    p((|x: i64| (|y: i64| x - y)(1))(10));
    nl();
}
