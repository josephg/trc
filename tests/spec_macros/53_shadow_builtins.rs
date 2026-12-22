// A program may define macros with the names of the standard ones, in part of the file or by import; and macros named
// like fns, types and locals.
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
// Prints a text, a bar and a space.
fn s(t: &str) {
    let b = t.as_bytes();
    for i in 0..b.len() {
        put(b[i]);
    }
    put(b'|');
    put(b' ');
}

fn standard(x: i64) -> i64 {
    assert!(x > 0);
    if matches!(x, 1..=9) { 1 } else { 2 }
}
mod mine {
    macro_rules! assert_ {
        ($c:expr) => {
            crate::p($c as i64)
        };
    }
    pub(crate) use assert_ as debug_assert;
    pub fn run() {
        debug_assert!(1 > 2);
        self::debug_assert!(true);
    }
}
macro_rules! assert {
    ($c:expr $(, $($t:tt)*)?) => {
        if !$c {
            s("not");
            s(stringify!($c));
        }
    };
}
macro_rules! panic {
    ($m:literal) => {
        s($m)
    };
}
macro_rules! matches {
    ($a:expr, $b:expr) => {
        $a + $b
    };
}
macro_rules! line {
    () => {
        777
    };
}
macro_rules! try_ {
    ($e:expr) => {
        $e
    };
}
macro_rules! vec {
    ($x:ident as $t:ty) => {
        $x as $t
    };
    ($($e:expr),*) => {
        [$($e),*]
    };
}
fn matches(a: i64) -> i64 {
    matches!(a, 1)
}
fn main() {
    p(standard(5));
    mine::run();
    nl();
    assert!(1 > 2, "ignored {}", 5);
    assert!(1 < 2);
    panic!("calm");
    p(matches!(3, 4));
    p(matches(4));
    p(line!());
    nl();
    let vec = vec![1i64, 2, 3];
    p(vec![vec[2], vec[1]][0]);
    let p2 = try_!(vec[0]);
    p(p2);
    let line = 5u8;
    p(vec!(line as i64));
    nl();
}
