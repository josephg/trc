// Many arguments, results in memory, recursion and control flow.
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
struct R {
    a: i64,
    b: i64,
    c: i64,
}
fn fix(f: &dynless::Rec, n: i64) -> i64 {
    (f.f)(f, n)
}
mod dynless {
    pub struct Rec {
        pub f: fn(&Rec, i64) -> i64,
    }
}
fn lots<F: Fn(i64, i64, u8, &str, R, i64, [i64; 2], i64, i64) -> R>(f: F) -> R {
    f(1, 2, 3, "four", R { a: 5, b: 6, c: 7 }, 8, [9, 10], 11, 12)
}
fn ptr(f: fn(i64, i64, u8, &str, R, i64, [i64; 2], i64, i64) -> R) -> R {
    f(1, 2, 3, "four", R { a: 5, b: 6, c: 7 }, 8, [9, 10], 11, 12)
}
fn many(a: i64, b: i64, c: u8, d: &str, e: R, f: i64, g: [i64; 2], h: i64, i: i64) -> R {
    R { a: a + b + c as i64, b: d.len() as i64 + e.c + f, c: g[1] * h + i }
}
fn show(r: R) {
    p(r.a);
    p(r.b);
    p(r.c);
}
fn slices<F: Fn(&[i64]) -> &[i64]>(f: F, x: &[i64]) -> usize {
    f(f(x)).len()
}
fn fib(n: i64) -> i64 {
    let go = |k| fib(n - k);
    if n < 2 { n } else { go(1) + go(2) }
}
fn main() {
    show(lots(many));
    show(ptr(many));
    let k = 1000;
    show(lots(|a, _, c, d, e, f, g, h, i| R { a: k + a, b: c as i64 * d.len() as i64 + e.b + f, c: g[0] + h - i }));
    show(ptr(|_, _, _, _, e, _, _, _, _| e));
    nl();
    let fact = dynless::Rec { f: |me, n| if n < 2 { 1 } else { n * fix(me, n - 1) } };
    p(fix(&fact, 10));
    p(fib(15));
    p(slices(|x| &x[1..], &[1, 2, 3, 4]) as i64);
    let mut out = [0; 8];
    let mut n = 0;
    'o: for i in 0..10 {
        let mut push = |x| {
            if n == out.len() {
                return false;
            }
            out[n] = x;
            n += 1;
            true
        };
        for j in 0..i {
            if j == 2 {
                continue 'o;
            }
            if !push(i * 10 + j) {
                break 'o;
            }
        }
    }
    for i in 0..n {
        p(out[i]);
    }
    nl();
    let mut x = 3;
    let mut f = |go: bool| {
        let y = if go { x } else { return -1 };
        while x < 100 {
            x *= 2;
            if x == 48 {
                break;
            }
        }
        y
    };
    p(f(false));
    p(f(true));
    p(f(true));
    p(x);
    let c = 'c';
    let is = |d| d == c || d == 'x';
    p(is('c') as i64 * 100 + is('x') as i64 * 10 + is('y') as i64);
    let get = |i: usize| -> Result { if i < 3 { Result::Ok(i as i64) } else { Result::Err } };
    p(match get(2) { Result::Ok(x) => x, Result::Err => -5 });
    p(match get(3) { Result::Ok(x) => x, Result::Err => -5 });
    nl();
}
enum Result {
    Ok(i64),
    Err,
}
