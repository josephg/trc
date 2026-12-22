// Token munchers: a small language of statements, and a calculator without precedence.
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

macro_rules! prog {
    () => {};
    (let $v:ident = $e:expr; $($rest:tt)*) => { let mut $v: i64 = $e; prog!($($rest)*); };
    (set $v:ident = $e:expr; $($rest:tt)*) => { $v = $e; prog!($($rest)*); };
    (inc $v:ident; $($rest:tt)*) => { $v += 1; prog!($($rest)*); };
    (inc $v:ident by $e:expr; $($rest:tt)*) => { $v += $e; prog!($($rest)*); };
    (print $l:literal; $($rest:tt)*) => { s($l); prog!($($rest)*); };
    (print $e:expr; $($rest:tt)*) => { p($e); prog!($($rest)*); };
    (print; $($rest:tt)*) => { nl(); prog!($($rest)*); };
    (while ($($c:tt)*) { $($b:tt)* } $($rest:tt)*) => { while $($c)* { prog!($($b)*); } prog!($($rest)*); };
    (if ($c:expr) { $($a:tt)* } else { $($b:tt)* } $($rest:tt)*) => {
        if $c { prog!($($a)*); } else { prog!($($b)*); }
        prog!($($rest)*);
    };
    (repeat $n:tt $v:ident { $($b:tt)* } $($rest:tt)*) => {
        for $v in 0..$n { prog!($($b)*); }
        prog!($($rest)*);
    };
}
macro_rules! calc {
    (= $acc:expr) => { $acc };
    ($acc:expr => plus $n:tt $($rest:tt)*) => { calc!($acc + num!($n) => $($rest)*) };
    ($acc:expr => minus $n:tt $($rest:tt)*) => { calc!($acc - num!($n) => $($rest)*) };
    ($acc:expr => times $n:tt $($rest:tt)*) => { calc!($acc * num!($n) => $($rest)*) };
    ($acc:expr => then double $($rest:tt)*) => { calc!({ let t = $acc; t + t } => $($rest)*) };
    ($acc:expr =>) => { calc!(= $acc) };
}
macro_rules! num {
    (one) => { 1i64 };
    (two) => { 2i64 };
    (three) => { 3i64 };
    (($($t:tt)*)) => { words!($($t)*) };
    ($n:tt) => { $n };
}
macro_rules! words {
    ($n:tt $($rest:tt)*) => { calc!(num!($n) => $($rest)*) };
}
fn main() {
    prog! {
        let a = 1;
        let b = 10;
        print "start";
        while (a < 200) {
            set a = a * 3;
            inc b;
            if (a % 2 == 1 && b % 2 == 0) { print a; } else { inc b by 2; }
        }
        print;
        repeat 3 i {
            repeat (2 + 1) j {
                if (i == j) { print i * 10; } else { print "-"; }
            }
        }
        print;
        let a = a + b;
        print a;
    }
    nl();
    p(words!(two plus three times two));
    p(words!(two plus (three times two) minus one));
    p(words!(10 minus 4 then double times three));
    p(words!((one plus one) times (two plus two then double)));
    nl();
}
