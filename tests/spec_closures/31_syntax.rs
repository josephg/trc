// SPEC 11.1, 3.4 and 3.5. Where closures start and end: next to `||` and `|`, blocks, types and other
// operators.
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
struct S {
    x: i64,
}
#[derive(Clone, Copy)]
enum Opt<T> {
    None,
    Some(T),
}
fn call<R, F: Fn() -> R>(f: F) -> R {
    f()
}
fn on<T, R, F: Fn(T) -> R>(t: T, f: F) -> R {
    f(t)
}
fn get(neg: bool) -> fn(i64) -> i64 {
    if neg {
        return |x| -x;
    }
    |x| x
}
fn yes(b: bool) -> bool {
    p(b as i64);
    b
}
fn main() {
    let (a, b) = (yes(true), yes(false));
    p((a || b) as i64);
    p(call(|| a || b) as i64);
    p(call(|| b || call(|| b || a)) as i64);
    p(on(5, |x|x|2));
    p(on(5, |x| x | on(8, |y|y|x)));
    p(call(||||7)());
    nl();
    // After a block-like statement, `||` and `|` start closures.
    if a {
        p(1);
    }
    || yes(true);
    {
        p(2);
    }
    |x: i64| p(x);
    match 1 {
        _ => {}
    }
    move || p(3);
    let m = match a {
        true => |x| x + 1,
        false => |x: i64| x + 2,
    };
    p(m(1));
    nl();
    // Bodies with literals of structs, casts, blocks followed by operators, assignments, ranges of indexes.
    p(on(3, |x| S { x }).x);
    p(on(3, |x| S { x: x + 1 }.x));
    p(on(300i64, |x| x as u8) as i64);
    p(on(4, |x| { x } + 1));
    p(on(4, |x| if x > 3 { 1 } else { 2 } * 10));
    p(on(4, |x| -> i64 { x } ) + 1);
    if on(1, |x| x == 1) {
        p(8);
    }
    if (|| S { x: 1 }.x == 1)() {
        p(9);
    }
    match (|s: S| s)(S { x: 6 }) {
        S { x } => p(x),
    }
    let v = [1i64, 2, 3];
    for i in (|| 1)()..(|x| x + 2)(1usize) {
        p(v[(|j: usize| 3 - j)(i)]);
    }
    p(on(&v[1..], |s| s[0]));
    nl();
    // Types of parameters that end in `>`.
    let f = |x: Opt<Opt<i64>>| match x {
        Opt::Some(Opt::Some(n)) => n,
        _ => 0,
    };
    p(f(Opt::Some(Opt::Some(4))));
    let f = |g: fn(i64) -> i64, s: &[i64], (x, y): (i64, i64), &z: &i64, _: ()| -> i64 { g(s[0]) + x * y + z };
    p(f(get(true), &v, (5, 6), &7, ()));
    let r = loop {
        break |x: i64| x * 2;
    };
    p(r(4));
    let mut n = 0i64;
    let mut set = |x| n = x;
    set(5);
    p(n);
    let q = [|x: i64| x + 1, |x| x + 2, |x| x + 3];
    p(q[2](0) * q[0](1));
    let t = (|| 1i64, |x: i64| x, || (2i64, 3i64));
    p((t.0)() + (t.1)(4) + (t.2)().1);
    nl();
}
