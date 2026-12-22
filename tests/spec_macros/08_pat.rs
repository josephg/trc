// `pat` (2021: with `|` at the top) and `pat_param`; bindings of a pattern argument are visible in the caller's
// expressions.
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

enum Shape {
    Dot,
    Circle(i64),
    Rect { w: i64, h: i64 },
}
enum Opt<T> {
    None,
    Some(T),
}
use Shape::*;
macro_rules! when {
    ($e:expr; $($p:pat => $r:expr),+ $(,)?) => {
        match $e {
            $($p => $r,)+
        }
    };
}
macro_rules! when_or {
    ($e:expr; $($p:pat_param)|+ => $r:expr) => {
        match $e {
            $($p)|+ => $r,
            _ => 0,
        }
    };
}
macro_rules! is {
    ($e:expr, $p:pat $(if $g:expr)?) => {
        match $e {
            $p $(if $g)? => true,
            _ => false,
        }
    };
}
macro_rules! get {
    ($e:expr, $p:pat => $r:expr, $o:expr) => {
        if let $p = $e { $r } else { $o }
    };
}
macro_rules! split {
    ($p:pat = $e:expr) => {
        let $p = $e;
    };
}
macro_rules! lambda {
    ($p:pat_param in $t:ty => $e:expr) => {
        |$p: $t| $e
    };
}
macro_rules! sum {
    ($p:pat in $n:expr => $e:expr) => {{
        let mut t = 0;
        for $p in 0..$n {
            t += $e;
        }
        t
    }};
}
const LIMIT: i64 = 9;
fn b(x: bool) {
    p(x as i64);
}
fn size(s: &Shape) -> i64 {
    when!(s; Dot => 1, Circle(r) => *r * 3, Rect { w, h } => w.wrapping_mul(*h))
}
fn main() {
    p(size(&Dot));
    p(size(&Circle(4)));
    p(size(&Rect { w: 5, h: 6 }));
    nl();
    p(when!(3; 1 | 2 => 10, 3 | 4 => 20, _ => 30));
    p(when!(7; 0..=5 => 10, x @ 6..=8 => x * 100, _ => 30,));
    p(when!((1, 2); (0, _) | (_, 0) => 1, (a, b) => a + b));
    p(when_or!(4; 2 | 4 | 6 => 77));
    p(when_or!(5; 2 | 4 | 6 => 77));
    p(when_or!(9; LIMIT => 78));
    nl();
    b(is!(Circle(2), Circle(_) | Dot));
    b(is!(Rect { w: 1, h: 1 }, Circle(_) | Dot));
    b(is!(Circle(2), Circle(r) if r > 2));
    b(is!(&Circle(3), Circle(r) if *r > 2));
    b(is!(Opt::Some((1, 'x')), Opt::Some((1 | 2, 'a'..='z'))));
    nl();
    p(get!(Opt::Some(5), Opt::Some(x) => x + 1, 0));
    p(get!(Opt::<i64>::None, Opt::Some(x) => x + 1, 0));
    p(get!(Opt::Some([1, 2]), Opt::Some(ref a) => a[1], 0));
    split!((a, mut c) = (1, 2));
    c += a;
    split!(&d = &c);
    split!(_ = d);
    p(d);
    let f = lambda!((x, y) in (i64, i64) => x * 10 + y);
    p(f((4, 2)));
    p(sum!(i in 5 => i * i));
    p(sum!(_ in 5 => 2));
    nl();
}
