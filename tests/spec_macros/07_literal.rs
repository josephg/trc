// `literal` arguments: numbers with a sign, characters, texts, bytes and bools. Literals in a matcher are compared as
// written (`0x0` is not `0`). One passed on as `literal` matches only `literal`, one passed on as `tt` also itself.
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

macro_rules! kind {
    (0) => { 1 };
    (1u8) => { 2 };
    ("a") => { 3 };
    ('a') => { 4 };
    (true) => { 5 };
    (- 7) => { 6 };
    ($l:literal) => { 7 };
    ($i:ident) => { 8 };
    ($($t:tt)*) => { 9 };
}
macro_rules! forward {
    ($l:literal) => {
        kind!($l)
    };
}
macro_rules! forward_tt {
    ($l:tt) => {
        kind!($l)
    };
}
macro_rules! table {
    ($($name:ident: $t:ty = $l:literal;)*) => {
        $(const $name: $t = $l;)*
    };
}
macro_rules! code {
    ($x:expr; $($l:literal)|+ => $a:expr, $m:literal => $b:expr) => {
        match $x {
            $($l)|+ => $a,
            $m => $b,
            _ => -1,
        }
    };
}
macro_rules! text {
    ($t:literal) => {
        ($t, $t.len() as i64)
    };
}
table! {
    SMALL: i8 = -128;
    BIG: u64 = 0xffff_ffff_ffff_fff0;
    CH: char = 'z';
    BYTE: u8 = b'\n';
    YES: bool = true;
    NAME: &str = "name\t\"q\"";
    BYTES: &[u8; 3] = b"abc";
}
fn main() {
    p(kind!(0));
    p(kind!(0u8));
    p(kind!(0x0));
    p(kind!(1u8));
    p(kind!(1));
    p(kind!("a"));
    p(kind!("b"));
    p(kind!('a'));
    p(kind!(true));
    p(kind!(false));
    p(kind!(-7));
    p(kind!(-8));
    p(kind!(b"a"));
    p(kind!(x));
    p(kind!(+ x));
    p(kind!());
    nl();
    p(forward_tt!(0));
    p(forward_tt!(1u8));
    p(forward!(5));
    p(forward!(-5));
    p(forward!(true));
    nl();
    p(SMALL as i64);
    p((BIG % 1000) as i64);
    p(CH as i64);
    p(BYTE as i64);
    p(YES as i64);
    s(NAME);
    p(BYTES[1] as i64);
    nl();
    p(code!(5i64; 1 | 5 | -9 => 10, -3 => 20));
    p(code!(-9i64; 1 | 5 | -9 => 10, -3 => 20));
    p(code!(-3i64; 1 | 5 | -9 => 10, -3 => 20));
    p(code!('b'; 'a' => 10, 'b' => 20));
    p(code!(b'z'; b'a' => 10, b'b' => 20));
    let t = text!("four");
    s(t.0);
    p(t.1);
    nl();
}
