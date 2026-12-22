// Private arms marked with `@`, a table of cases, and a macro with a small grammar of options.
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

macro_rules! query {
    (@opt limit $n:expr, $l:ident, $s:ident, $r:ident) => { $l = $n; };
    (@opt step $n:expr, $l:ident, $s:ident, $r:ident) => { $s = $n; };
    (@opt reverse $n:expr, $l:ident, $s:ident, $r:ident) => { $r = $n; };
    (@test $x:expr, all) => { true };
    (@test $x:expr, (not $($t:tt)*)) => { !query!(@test $x, $($t)*) };
    (@test $x:expr, (either $a:tt or $b:tt)) => { query!(@test $x, $a) || query!(@test $x, $b) };
    (@test $x:expr, (multiple of $k:literal)) => { $x % $k == 0 };
    (@test $x:expr, ($op:tt $k:literal)) => { $x $op $k };
    (from $a:ident where $t:tt $(with $($o:ident = $n:expr),+)?) => {{
        let (mut limit, mut step, mut reverse) = (100usize, 1usize, false);
        $($(query!(@opt $o $n, limit, step, reverse);)+)?
        let mut i = 0;
        let mut found = 0;
        while i < $a.len() && found < limit {
            let x = if reverse { $a[$a.len() - 1 - i] } else { $a[i] };
            if query!(@test x, $t) {
                p(x);
                found += 1;
            }
            i += step;
        }
        nl();
        found as i64
    }};
}
macro_rules! cases {
    ($f:ident $($name:literal: $in:tt => $want:expr;)+) => {
        $(
            s($name);
            put(if cases!(@call $f $in) == $want { b'+' } else { b'-' });
            put(b' ');
        )+
        nl();
    };
    (@call $f:ident ($($a:expr),*)) => { $f($($a),*) };
}
fn clamp(x: i64, lo: i64, hi: i64) -> i64 {
    if x < lo { lo } else if x > hi { hi } else { x }
}
fn main() {
    let a = [5i64, 12, 7, 18, 3, 24, 9, 30];
    let n = query!(from a where all);
    p(n);
    p(query!(from a where (> 8) with limit = 3));
    p(query!(from a where (multiple of 3) with reverse = true, limit = 2));
    p(query!(from a where (either (multiple of 5) or (== 7))));
    p(query!(from a where (not (either (< 10) or (> 20))) with step = 1 + 2));
    p(query!(from a where (not (not all))));
    nl();
    cases! {
        clamp
        "low": (-5, 0, 10) => 0;
        "high": (15, 0, 10) => 10;
        "mid": (5, 0, 10) => 5;
        "wrong": (5, 0, 10) => 6;
    }
}
