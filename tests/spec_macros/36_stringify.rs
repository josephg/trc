// `stringify!`: single tokens, tokens next to each other, fragments, and lengths and bytes of the results.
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

macro_rules! name {
    ($n:ident) => {
        stringify!($n)
    };
}
macro_rules! show {
    ($e:expr) => {
        s(stringify!($e));
        p($e);
    };
}
macro_rules! raw {
    ($($t:tt)*) => {
        stringify!($($t)*)
    };
}
macro_rules! named {
    ($($f:ident),*) => {
        $(
            fn $f() -> i64 {
                s(stringify!($f));
                stringify!($f).len() as i64
            }
        )*
        const NAMES: &[&str] = &[$(stringify!($f)),*];
    };
}
macro_rules! check {
    ($($c:expr),*) => {
        $(
            if !$c {
                s(stringify!($c));
            }
        )*
    };
}
macro_rules! ty_name {
    ($t:ty) => {
        stringify!($t)
    };
}
named!(alpha, beta_2);
fn main() {
    s(stringify!(abc));
    s(stringify!(12u8));
    s(stringify!("a\n\"b\""));
    s(stringify!('\''));
    s(stringify!(b"x"));
    s(stringify!('static));
    s(stringify!(->));
    s(stringify!(self));
    s(stringify!());
    nl();
    s(name!(ident));
    s(name!(type));
    s(raw!(a b));
    s(raw!(fn f));
    s(raw!(0x1F));
    nl();
    show!(1 + 2);
    show!(5);
    let x = 4;
    show!(x);
    show!(x * 2 - 1);
    show!(-x);
    show!((x + 1) * 2);
    nl();
    s(stringify!(1 + 2));
    s(stringify!(a, b));
    s(stringify!(x.y));
    s(stringify!(a::b));
    s(stringify!(f(x)));
    s(stringify!(&x));
    s(stringify!(a // comment
        b));
    nl();
    p(alpha() + beta_2());
    s(NAMES[0]);
    s(NAMES[1]);
    check!(x == 4, x == 5, x > 1 && x < 3);
    s(ty_name!(u8));
    s(ty_name!(&str));
    s(ty_name!((i64, u8)));
    p(stringify!(abc).as_bytes()[1] as i64);
    nl();
}
