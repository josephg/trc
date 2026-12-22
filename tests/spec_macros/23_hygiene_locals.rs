// A local made by a macro is another one than the caller's of the same name, in both directions.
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

macro_rules! using_a {
    ($e:expr) => {{
        let a = 42;
        let _ = a;
        $e
    }};
}
macro_rules! swap {
    ($x:ident, $y:ident) => {
        let tmp = $x;
        $x = $y;
        $y = tmp;
    };
}
macro_rules! declare {
    ($v:ident) => {
        let $v: i64 = 5;
        let hidden: i64 = 6;
        p($v * hidden);
    };
}
macro_rules! shadow {
    ($x:ident) => {{
        let x = 100;
        let $x = $x + 1;
        x + $x
    }};
}
macro_rules! nested {
    ($e:expr) => {{
        let x = 1000;
        x + twice!($e + x)
    }};
}
macro_rules! twice {
    ($e:expr) => {{
        let x = 2;
        x * $e
    }};
}
macro_rules! pattern {
    ($e:expr, $r:expr) => {
        match $e {
            (x, y) => x * 10 + y + $r,
        }
    };
}
macro_rules! for_loop {
    ($i:ident, $b:expr) => {
        for i in 0..3 {
            let $i = i * 10;
            p($b + i);
        }
    };
}
macro_rules! closure {
    ($x:ident => $e:expr) => {
        |$x: i64| {
            let x = 7;
            $e + x
        }
    };
}
macro_rules! accumulate {
    ($($e:expr),*) => {{
        let mut t = 0;
        $(
            let v = $e;
            t = t * 10 + v;
        )*
        t
    }};
}
fn main() {
    let a = 1;
    p(using_a!(a * 2));
    let (mut x, mut y, tmp) = (3, 4, 9);
    swap!(x, y);
    p(x * 100 + y * 10 + tmp);
    let hidden = 1;
    declare!(z);
    p(z + hidden);
    nl();
    p(shadow!(x));
    p(shadow!(y));
    p(x);
    p(nested!(x));
    p(pattern!((1, 2), x + y));
    nl();
    for_loop!(i, i * 100);
    let i = 5;
    for_loop!(j, i + j);
    nl();
    p(closure!(x => x * 2)(10));
    p(closure!(q => x * q)(10));
    let (t, v) = (1, 2);
    p(accumulate!(t, v, t + v, { let t = 8; t }));
    p(x + y + t + v);
    nl();
}
