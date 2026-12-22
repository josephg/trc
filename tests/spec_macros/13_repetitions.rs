// `$(..)*`, `+` and `?`, with and without separators, at the end, in the middle and empty.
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

macro_rules! sum {
    ($($e:expr),*) => { 0 $(+ $e)* };
}
macro_rules! sum_trailing {
    ($($e:expr),* $(,)?) => { 0 $(+ $e)* };
}
macro_rules! each_ends {
    ($($e:expr,)*) => { 0 $(+ $e)* };
}
macro_rules! at_least_one {
    ($($e:expr);+) => { [$($e),+] };
}
macro_rules! optional {
    ($a:expr $(, $b:expr)?) => { $a $(* $b)? };
}
macro_rules! default {
    ($a:expr) => { default!($a, 100) };
    ($a:expr, $b:expr) => { $a + $b };
}
macro_rules! no_separator {
    ($($a:ident $b:literal)*) => { 0 $(+ $a * $b)* };
}
macro_rules! middle {
    (< $($i:ident)* | $($e:expr),*; $last:expr) => { (0 $(+ $i)*) * 100 + (0 $(+ $e)*) * 10 + $last };
}
macro_rules! flags {
    ($($a:ident)? $(+ $b:literal)? $(; $($c:ident),+)?) => {
        0 $(+ $a)? $(+ 10 * $b)? $($(+ 100 * $c)+)?
    };
}
macro_rules! array {
    () => { [0i64; 0] };
    ($($e:expr),+ $(,)?) => { [$($e),+] };
    ($e:expr; $n:expr) => { [$e; $n] };
}
macro_rules! statements {
    ($($v:ident = $e:expr),*) => { $(let $v = $e;)* };
}
fn total(a: &[i64]) -> i64 {
    let mut t = 0;
    for i in 0..a.len() {
        t = t * 10 + a[i];
    }
    t
}
fn main() {
    p(sum!());
    p(sum!(1));
    p(sum!(1, 2, 3));
    p(sum_trailing!());
    p(sum_trailing!(1, 2,));
    p(sum_trailing!(1, 2));
    p(each_ends!(4, 5,));
    nl();
    p(total(&at_least_one!(7)));
    p(total(&at_least_one!(7; 8; 9)));
    p(optional!(6));
    p(optional!(6, 7));
    p(default!(1));
    p(default!(1, 2));
    let (x, y) = (3, 4);
    p(no_separator!());
    p(no_separator!(x 5 y 6));
    nl();
    p(middle!(< | ; 1));
    p(middle!(<x y|1, 2;3));
    p(flags!());
    p(flags!(x));
    p(flags!(+ 2));
    p(flags!(x + 2; x, y));
    p(flags!(; y));
    nl();
    p(array!().len() as i64);
    p(total(&array![1, 2, 3,]));
    p(total(&array![5; 3]));
    statements!(a = 1, b = a + 1, c = b * b);
    p(a + b + c);
    statements!();
    nl();
}
