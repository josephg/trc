// Order of evaluation.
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
fn t(x: i64) -> i64 {
    p(x);
    x
}
fn three<A, F: Fn(A) -> i64, G: FnOnce(i64) -> A>(f: F, a: G, z: i64) -> i64 {
    p(-1);
    f(a(z))
}
fn mid<A: Copy, F: Fn(A) -> i64>(x: i64, f: F, a: A, y: i64) -> i64 {
    f(a) + x + y
}
struct M {
    v: [i64; 2],
}
fn pair(a: i64, b: i64) -> M {
    M { v: [t(a), t(b)] }
}
fn main() {
    let k = 2;
    p(three(|x| x * k, |z| z + t(7), t(1)));
    nl();
    p(mid(t(1), |m: M2| m.0 + k, M2(t(2)), t(3)));
    p(mid(t(1), |m| m.0 + k, M2(t(2)), t(3)));
    let q = 1000;
    p(mid(t(q), |m| m.0 + q + k, M2(t(q + 2)), t(q + 3)));
    nl();
    // The closure is made (and copies what it moves) at its place among the arguments.
    let mut c = 1;
    p(mid(
        t(4),
        move |x: i64| x * 100 + c,
        {
            c += 1;
            t(c)
        },
        {
            c += 1;
            t(c)
        },
    ));
    p(mid(
        t(4),
        move |m| m.0 * 100 + c,
        M2({
            c += 1;
            t(c)
        }),
        {
            c += 1;
            t(c)
        },
    ));
    p(c);
    nl();
    let f = |a: i64, b: i64| t(a) * 10 + t(b);
    p(f(t(1), t(2)) + (|x| t(x))(t(3)));
    let g = |m: M| m.v[0] + m.v[1];
    p(g(pair(8, 9)));
    // Which fn is called is decided before its arguments.
    let mut h: fn(i64) -> i64 = t;
    p(h({
        h = |x| x * 2;
        5
    }));
    p(h(5));
    nl();
    let mut a = [0i64; 4];
    let mut i = 0;
    let mut next = || {
        i += 1;
        i
    };
    a[next()] = next() as i64;
    a[(|x: usize| x + 1)(2)] += 5;
    p(a[0] * 1000 + a[1] * 100 + a[2] * 10 + a[3]);
    p(i as i64);
    nl();
}
#[derive(Clone, Copy)]
struct M2(i64);
