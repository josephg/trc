// SPEC 11.4 and 4.3. Names in closures: parameters, locals and captures shadow each other, fns and constants
// stay.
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

mod m {
    pub fn f(x: i64) -> i64 {
        x + 1000
    }
    pub const K: i64 = 9;
}
use m::f;
use m::K;
fn g(x: i64) -> i64 {
    x + 2000
}
fn call<F: Fn(i64) -> i64>(f: F, g: i64) -> i64 {
    // `f` is the parameter here; `g` is a number, but `self::g` is still the fn.
    f(g) + self::g(g)
}
fn main() {
    let x = 1;
    let h = |x: i64| x * 2;
    p(h(5) + x);
    let h = |y: i64| {
        let y = y + x;
        let x = y * 10;
        {
            let x = x + 1;
            p(x);
        }
        x
    };
    p(h(2));
    // The new variable is not in scope in its own initialiser.
    let f = |x: i64| f(x) + 1;
    p(f(1));
    let f = |x: i64| f(x) * 2;
    p(f(1));
    p(call(f, 3));
    p(m::f(1));
    nl();
    let x = |x: i64| x + 1;
    let x = x(x(5));
    p(x);
    // The closure refers to the variable it was made with.
    let v = 1;
    let r = || v;
    let v = 2;
    p(r() * 10 + v);
    let g = |g: i64| g - K;
    p(g(10));
    let a = |K_: i64, (a, b): (i64, i64)| K_ + a * b;
    p(a(1, (2, 3)));
    // Names that are bound in the body are not captured, before that they are.
    let z = 4;
    let k = || {
        let a = z;
        let z = 'c';
        let b = z as i64;
        a * 1000 + b
    };
    p(k());
    for z in 0..2i64 {
        let k = |a: i64| match a {
            z if z > 5 => z,
            _ => z,
        };
        p(k(7) * 10 + k(1));
    }
    p(z);
    nl();
}
