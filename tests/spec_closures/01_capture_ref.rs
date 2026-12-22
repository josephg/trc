// SPEC 11.4. Variables that are only read are captured by shared reference: the same place, still usable
// outside.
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

struct S {
    a: i64,
    b: [i64; 3],
}
fn call<R, F: Fn() -> R>(f: &F) -> R {
    f()
}
fn addr<T>(t: &T) -> *const T {
    t
}
static LIMIT: i64 = 70;
const STEP: i64 = 7;
fn param(x: i64, y: &i64) -> i64 {
    let f = || x * 10 + *y;
    f() + x
}
fn main() {
    let x = 5i64;
    let f = || addr(&x);
    p((f() == addr(&x)) as i64);
    p((call(&f) == addr(&x)) as i64);
    let s = S { a: 3, b: [4, 5, 6] };
    let g = |i: usize| s.a * 100 + s.b[i];
    p(g(0));
    p(s.a);
    p(g(2));
    let whole = || addr(&s);
    p((whole() == addr(&s)) as i64);
    nl();
    // Two closures share a variable, and one uses the other.
    let h = |k: i64| x + k;
    let hh = |k: i64| h(k) * x;
    p(h(1));
    p(hh(2));
    p(h(3) + hh(4) + x);
    nl();
    // Neither statics nor constants are captured.
    let c = || LIMIT + STEP;
    p(c());
    p(param(6, &7));
    // Assigned before the closure is made, and between two of them.
    let mut m = 1;
    m += 1;
    let r1 = {
        let f = || m;
        f()
    };
    m += 10;
    let f = || m;
    p(r1);
    p(f());
    // Declared first, initialised later.
    let late;
    late = 9i64;
    let f = || late;
    p(f());
    nl();
}
