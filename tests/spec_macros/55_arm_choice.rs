// Which arm is taken: the first that fits as a whole; keywords and punctuation decide; arms that need no `expr` to be
// parsed come first, since a failure inside an `expr` is an error and not the next arm.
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

macro_rules! op {
    (add $($r:tt)*) => { 1 };
    ($a:ident add) => { 2 };
    ($a:ident $b:ident) => { 3 };
    ($a:ident) => { 4 };
    ($a:ident,) => { 5 };
    ($a:tt $(, $b:tt)*) => { 6 };
    ($a:tt $(, $b:tt)*,) => { 7 };
    (=> $e:expr) => { 8 };
    (= > $e:expr) => { 9 };
    ($a:tt ; $($b:tt);+) => { 10 };
    ($a:tt ; $($b:tt);+ ; end) => { 11 };
    ($($rest:tt)*) => { 12 };
}
macro_rules! keyword {
    (fn) => { 1 };
    (self) => { 2 };
    (_) => { 3 };
    ($i:ident) => { 4 };
    ($l:literal) => { 5 };
    ($t:tt) => { 6 };
}
macro_rules! shape {
    (()) => { 1 };
    (($a:tt)) => { 2 };
    (($($a:tt)*)) => { 3 };
    ([]) => { 4 };
    ([$($a:expr),*]) => { 5 };
    ({ $($k:ident: $v:expr),* $(,)? }) => { 6 };
    ({ $($a:tt)* }) => { 7 };
}
macro_rules! kind {
    ($i:ident) => { 1 };
    ($i:ident ($($a:tt)*)) => { 2 };
    ($i:ident :: $($a:tt)*) => { 3 };
    (& $($a:tt)*) => { 4 };
    ($l:literal) => { 5 };
    ($l:literal $($a:tt)+) => { 6 };
    ($e:expr) => { 7 };
}
macro_rules! typed {
    (impl $t:ident) => { 1 };
    (impl $t:ident for $u:ty) => { 2 };
    (impl $t:ident for $u:ty where $($w:tt)*) => { 3 };
}
// A repetition without a separator: the first `expr` takes all it can.
macro_rules! dashes {
    ($(- $e:expr)*) => { [$($e),*].len() as i64 };
}
macro_rules! row {
    ($($e:expr)*) => { [$($e),*].len() as i64 };
}
macro_rules! optional_mark {
    ($(#)? $(*)? $i:ident $(: $t:ty)? $(= $e:expr)?) => { 0 $(+ $e)? };
}
fn main() {
    p(op!(add));
    p(op!(add add));
    p(op!(x add));
    p(op!(x y));
    p(op!(x));
    p(op!(x,));
    p(op!(5));
    p(op!(x, y));
    p(op!(x, y,));
    nl();
    p(op!(=> 1));
    p(op!(= > 1));
    p(op!(x; y; z));
    p(op!(x; y; z; 1));
    p(op!(x y z));
    p(op!());
    nl();
    p(keyword!(fn));
    p(keyword!(self));
    p(keyword!(_));
    p(keyword!(match));
    p(keyword!(foo));
    p(keyword!(true));
    p(keyword!("a"));
    p(keyword!(+));
    p(keyword!([a b]));
    nl();
    p(shape!(()));
    p(shape!((x)));
    p(shape!((x y)));
    p(shape!([]));
    p(shape!([1, 2 + 3]));
    p(shape!({ a: 1, b: 2, }));
    p(shape!({ a 1 }));
    p(shape!({}));
    nl();
    p(kind!(a));
    p(kind!(a(1, 2)));
    p(kind!(a::b(3)));
    p(kind!(&a));
    p(kind!(7));
    p(kind!(7 + 1));
    p(kind!((7 + 1)));
    p(kind!(!true));
    nl();
    p(dashes!(-1 - 2 - 3));
    p(dashes!(- { 1 } - 2));
    p(row!(1 2 { 3 } 4 + 5));
    p(row!(1 -2 3));
    nl();
    p(typed!(impl A));
    p(typed!(impl A for Vec<u8>));
    p(typed!(impl A for (u8, i64) where anything goes));
    p(optional_mark!(x));
    p(optional_mark!(# * x: i64 = 5));
    p(optional_mark!(* x = 6));
    nl();
}
