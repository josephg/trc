// Several variables repeated together, in other orders and several times; separators that are not commas.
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

macro_rules! parallel {
    ($($a:ident),*; $($e:expr),*) => {
        $(let $a = $e;)*
    };
}
macro_rules! zip {
    ([$($a:expr),*] [$($b:expr),*]) => { 0 $(+ $a * $b)* };
}
macro_rules! rotate {
    ($($a:ident <- $b:expr),*) => {{
        let ($($a),*) = ($($b),*);
        [$($a),*]
    }};
}
macro_rules! arrows {
    ($($k:literal)=>*) => { [$($k),*] };
}
macro_rules! words {
    ($($k:literal)and*) => { [$($k),*] };
}
macro_rules! ors {
    ($($k:expr);*) => { false $(|| $k)* };
}
macro_rules! joined {
    ($($k:expr),+) => { $($k)&+ };
}
macro_rules! shifts {
    ($($k:expr),+) => { $($k)<<+ };
}
macro_rules! one {
    ($t:tt) => { 1 };
}
macro_rules! declare {
    ($($f:ident($($a:ident: $t:ty),*) => $r:expr;)*) => {
        $(fn $f($($a: $t),*) -> i64 { $r })*
        const COUNT: usize = 0 $(+ one!($f))*;
        fn run_all(x: i64) -> i64 {
            let mut t = 0;
            $(t = t * 10 + $f($(x as $t),*);)*
            t
        }
    };
}
declare! {
    first(a: i64) => a;
    second(a: i64, b: u8) => a + b as i64;
    third() => 3;
}
fn main() {
    parallel!(x, y, z; 1, x + 1, y * 5);
    p(x + y + z);
    parallel!(;);
    p(zip!([1, 2, 3] [4, 5, 6]));
    p(zip!([] []));
    let r = rotate!(a <- z, b <- x, c <- y);
    p(r[0] * 100 + r[1] * 10 + r[2]);
    nl();
    p(arrows!(1 => 2 => 3)[2]);
    p(words!(4 and 5 and 6)[1]);
    p(words!(9).len() as i64);
    p(ors!(false; x == 1) as i64);
    p(ors!() as i64);
    p(joined!(15, 7, 12 | 1));
    p(joined!(x + 1, z));
    p(shifts!(1, 2, 3));
    nl();
    p(COUNT as i64);
    p(run_all(2));
    nl();
}
