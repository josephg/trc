// Closures in closures, and shadowing.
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
struct S {
    v: [i64; 4],
    n: usize,
}
fn twice<F: FnMut()>(mut f: F) {
    f();
    f();
}
fn main() {
    let mut a = 1i64;
    let b = 10;
    twice(|| {
        twice(|| {
            a = a * 2 + b;
        });
        p(a);
    });
    p(a);
    nl();
    let mut s = S { v: [0; 4], n: 0 };
    let mut push = |x: i64| {
        let mut go = |y: i64| {
            s.v[s.n] = y;
            s.n += 1;
        };
        go(x);
        go(x + 1);
    };
    push(5);
    push(7);
    for i in 0..s.n {
        p(s.v[i]);
    }
    nl();
    let x = 1;
    let f = |x: i64| {
        let g = move |y: i64| {
            let x = x + y;
            let h = || x * 2;
            h() + x
        };
        g(3) + x
    };
    p(f(2) + x);
    let x = 100;
    p(f(2) + x);
    // Moves into the innermost.
    let arr = [3i64, 4, 5];
    let outer = move || {
        let inner = move |i: usize| arr[i] * b;
        inner(0) + inner(2)
    };
    p(outer());
    p(arr[1]);
    let r = &mut a;
    let mut add = |d: i64| {
        let mut deeper = |e: i64| *r += e;
        deeper(d);
        deeper(1);
    };
    add(10);
    add(20);
    *r += 1000;
    p(a);
    nl();
}
