// Macros and closures: closures made by macros, macro calls in closures, captures through expansions, macros that take
// a closure or write one around an expression.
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
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

macro_rules! lambda {
    ($($a:ident: $t:ty),* => $e:expr) => {
        |$($a: $t),*| $e
    };
    (move $($a:ident),* => $e:expr) => {
        move |$($a),*| $e
    };
}
macro_rules! compose {
    ($f:expr) => { $f };
    ($f:expr, $($g:expr),+) => {{
        let f = $f;
        let g = compose!($($g),+);
        move |x: i64| g(f(x))
    }};
}
macro_rules! lazy {
    ($c:expr, $e:expr) => {
        when($c, || $e)
    };
}
macro_rules! map {
    ($a:expr, |$x:ident| $e:expr) => {{
        let mut a = $a;
        for i in 0..a.len() {
            let $x = a[i];
            a[i] = $e;
        }
        a
    }};
}
macro_rules! call_now {
    ({ $($s:stmt;)* } => $e:expr) => {
        (|| { $($s;)* $e })()
    };
}
macro_rules! counter {
    ($n:ident, $step:expr) => {
        let mut count = 0;
        let mut $n = || {
            count += $step;
            count
        };
    };
}
fn when<F: FnOnce() -> i64>(c: bool, f: F) -> i64 {
    if c { f() } else { -1 }
}
fn apply<F: Fn(i64) -> i64>(f: F, n: i64) -> i64 {
    f(n) + f(n + 1)
}
fn noisy(n: i64) -> i64 {
    p(n);
    n
}
fn main() {
    let add = lambda!(a: i64, b: i64 => a + b);
    p(add(1, 2) * 2);
    let k = 10;
    p(apply(lambda!(move x => x * k), 3));
    p(apply(lambda!(x: i64 => lambda!(y: i64 => x * y)(2)), 3));
    let f = compose!(|x| x + 1, |x| x * 2, lambda!(z: i64 => z - k));
    p(f(9));
    nl();
    p(lazy!(false, noisy(5)));
    p(lazy!(true, noisy(5)));
    p(lazy!(k > 5, { let k = k + 1; noisy(k) }));
    nl();
    let a = map!([1i64, 2, 3], |v| v * v + k);
    p(a[0] + a[1] * 100 + a[2] * 10000);
    p(call_now!({ let q = k * 2; let r = q + 1; } => q * r));
    counter!(next, k);
    p(next() + next());
    counter!(other, { let count = 1; count });
    p(other() + other());
    p(next());
    nl();
    let d = D(1);
    let g = lambda!(move => d.0 + 1);
    p(g());
    lazy!(true, { let _t = D(2); p(g()); 0 });
    let h = compose!({ let e = D(3); move |x: i64| x + e.0 }, |x| x * 2);
    p(h(4));
    // Drops the closures, and what they own.
}
