// An argument is evaluated where and as often as the body mentions it, not at the call.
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

macro_rules! never {
    ($e:expr) => {
        0
    };
}
macro_rules! twice {
    ($e:expr) => {
        $e + $e
    };
}
macro_rules! once {
    ($e:expr) => {{
        let v = $e;
        v + v
    }};
}
macro_rules! swapped {
    ($a:expr, $b:expr) => {
        $b * 10 + $a
    };
}
macro_rules! max {
    ($a:expr, $b:expr) => {
        if $a > $b {
            $a
        } else {
            $b
        }
    };
}
macro_rules! lazy_or {
    ($a:expr, $($b:expr),+) => {
        $a $(|| $b)+
    };
}
macro_rules! until {
    ($c:expr => $body:expr) => {
        while !$c {
            $body;
        }
    };
}
macro_rules! assign {
    ($place:expr, $value:expr) => {
        $place = $value
    };
}
macro_rules! bump {
    ($place:expr, $value:expr) => {
        $place += $value
    };
}
fn t(n: i64) -> i64 {
    p(n);
    n
}
fn is(n: i64, r: bool) -> bool {
    p(n);
    r
}
fn main() {
    p(never!(t(1)));
    nl();
    p(twice!(t(2)));
    nl();
    p(once!(t(3)));
    nl();
    p(swapped!(t(4), t(5)));
    nl();
    p(max!(t(6), t(7)));
    p(max!(t(9), t(8)));
    nl();
    p(max!(max!(t(1), t(2)), max!(t(4), t(3))));
    nl();
    p(lazy_or!(is(1, false), is(2, true), is(3, true)) as i64);
    p(lazy_or!(is(1, true), is(2, true)) as i64);
    nl();
    let mut i = 0;
    until!(is(i, i == 3) => i += 1);
    nl();
    let mut a = [1i64, 2, 3];
    assign!(a[t(1) as usize], t(20));
    bump!(a[t(0) as usize], t(30));
    assign!(a[2], twice!(a[2]));
    p(a[0]);
    p(a[1]);
    p(a[2]);
    nl();
    // Reading a variable twice, with a change in between.
    let mut x = 1;
    p(twice!({
        x *= 3;
        x
    }));
    p(x);
    p(swapped!(x, { x += 1; x }));
    nl();
}
