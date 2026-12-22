// SPEC 11.4. Patterns as closure parameters, and captures of variables that patterns have bound.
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

#[derive(Clone, Copy)]
struct P {
    x: i64,
    y: i64,
}
struct W(i64, P);
enum Shape {
    Dot(P),
    Box { at: P, size: (i64, i64) },
    Empty,
}
fn each<T, F: FnMut((usize, &T))>(v: &[T], mut f: F) {
    for i in 0..v.len() {
        f((i, &v[i]));
    }
}
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(3)
}
fn apply<T, R, F: FnOnce(T) -> R>(t: T, f: F) -> R {
    f(t)
}
fn area(s: &Shape) -> i64 {
    match s {
        Shape::Dot(q) => call(|k| q.x * k + q.y),
        Shape::Box { at, size: (w, h) } => call(|k| at.x + *w * *h * k),
        Shape::Empty => call(|k| k),
    }
}
fn grow(s: &mut Shape) {
    match s {
        Shape::Dot(P { x, .. }) => {
            let mut f = |d| *x += d;
            f(1);
            f(2);
        }
        Shape::Box { size, .. } => {
            let mut f = |d| {
                size.0 += d;
                size.1 *= d;
            };
            f(2);
        }
        Shape::Empty => {}
    }
}
fn main() {
    let f = |P { x, y }: P, W(a, P { y: b, .. }): W| x * 1000 + y * 100 + a * 10 + b;
    p(f(P { x: 1, y: 2 }, W(3, P { x: 9, y: 4 })));
    let f = |(a, (b, c)), _: u8, &d: &i64| a * 100 + b * 10 + c + d;
    p(f((1i64, (2i64, 3i64)), 0, &4));
    let mut t = 0;
    each(&[P { x: 1, y: 2 }, P { x: 3, y: 4 }], |(i, q)| {
        t += q.x * q.y * (i as i64 + 1)
    });
    p(t);
    each(&[5i64, 6], |(i, &v)| t = t * 10 + v + i as i64);
    p(t);
    p(apply(&P { x: 7, y: 8 }, |P { x, y }| *x * *y));
    p(apply((1, 2), |(mut a, b)| {
        a += b;
        a * a
    }));
    let g = |mut n: i64| {
        n -= 1;
        n * n
    };
    p(g(4));
    let deep = |w @ W(n, _): &W| w.1.x + *n;
    p(deep(&W(5, P { x: 6, y: 0 })));
    nl();
    let mut s = Shape::Dot(P { x: 2, y: 1 });
    grow(&mut s);
    p(area(&s));
    let mut s = Shape::Box {
        at: P { x: 2, y: 1 },
        size: (3, 4),
    };
    grow(&mut s);
    p(area(&s));
    p(area(&Shape::Empty));
    // From `let`, `if let`, `for` and `ref` bindings.
    let W(a, ref q) = W(1, P { x: 5, y: 6 });
    p(call(|k| a * k + q.y));
    if let Shape::Box {
        at: P { x: ax, .. },
        size: (w, _),
    } = s
    {
        p(call(move |k| ax * k + w));
    }
    let W(ref mut n, _) = W(1, P { x: 0, y: 0 });
    let mut up = |d| {
        *n += d;
        *n
    };
    up(4);
    p(up(5));
    // An or-pattern and a guard which calls a closure.
    let big = |x: i64| x > 10;
    let class = |t: (i64, bool)| match t {
        (n, true) | (n, false) if big(n) => n,
        _ => 0,
    };
    p(class((11, true)));
    p(class((9, true)));
    nl();
}
