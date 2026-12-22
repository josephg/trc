// Macro calls where constants are needed: consts, statics, array lengths, discriminants, repeat counts, patterns by
// const, associated consts, and tables of a macro's making.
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

macro_rules! kib {
    ($n:expr) => {
        $n * 1024
    };
}
macro_rules! mask {
    ($($b:literal)|*) => {
        0 $(| 1 << $b)*
    };
}
macro_rules! len {
    ($($t:tt),*) => {
        0 $(+ one!($t))*
    };
}
macro_rules! one {
    ($t:tt) => {
        1
    };
}
macro_rules! table {
    ($n:ident: [$t:ty] = $($e:expr),* $(,)?) => {
        static $n: [$t; len!($($e),*)] = [$($e),*];
    };
    ($n:ident: $t:ty; $($k:ident $v:expr),*) => {
        static $n: &[($t, &str)] = &[$(($v, stringify!($k))),*];
    };
}
macro_rules! consts {
    ($t:ty: $($n:ident)*) => {
        consts!(@ $t; 0; $($n)*);
    };
    (@ $t:ty; $v:expr;) => {};
    (@ $t:ty; $v:expr; $n:ident $($r:ident)*) => {
        const $n: $t = $v;
        consts!(@ $t; $n + 1; $($r)*);
    };
}
const SIZE: usize = kib!(2) / 256;
static BITS: u32 = mask!(0 | 3 | 5);
table!(PRIMES: [u8] = 2, 3, 5, (7), 11,);
table!(NAMED: i64; one 1, two kib!(2));
consts!(u8: A B C D);
#[derive(Clone, Copy)]
enum Level {
    Low = mask!(1),
    Mid,
    High = kib!(1),
}
struct Buf {
    data: [u8; kib!(1) / 64],
    pair: [[i64; len!(a, b)]; len!(a, b, c)],
}
impl Buf {
    const AREA: usize = len!(x, y) * SIZE;
}
fn name(x: u8) -> i64 {
    match x {
        A => 10,
        B | C => 20,
        D => 30,
        _ => 40,
    }
}
fn main() {
    p(SIZE as i64);
    p(BITS as i64);
    p(PRIMES.len() as i64);
    p(PRIMES[3] as i64 + PRIMES[4] as i64);
    p(NAMED[1].0 + NAMED[0].1.len() as i64);
    p(Level::Low as i64);
    p(Level::Mid as i64);
    p(Level::High as i64);
    nl();
    let b = Buf { data: [1; kib!(1) / 64], pair: [[len!(a); 2]; len!(a, b, c)] };
    p(b.data.len() as i64);
    p(b.pair[2][1] + b.pair.len() as i64);
    p(Buf::AREA as i64);
    let z = [kib!(1i64); len!(a, b)];
    p(z[0] + z[1]);
    for i in 0..5u8 {
        p(name(i));
    }
    nl();
}
