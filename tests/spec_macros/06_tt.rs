// `tt` is one token or one group in delimiters. Lifetimes, literals with a suffix and operators of several characters
// are one token.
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

macro_rules! count {
    () => { 0 };
    ($head:tt $($tail:tt)*) => { 1 + count!($($tail)*) };
}
macro_rules! first {
    ($a:tt $($rest:tt)*) => { $a };
}
macro_rules! second {
    ($a:tt $b:tt $($rest:tt)*) => { $b };
}
macro_rules! apply {
    ($f:tt $args:tt) => { $f $args };
}
macro_rules! infix {
    ($a:tt $op:tt $b:tt) => { $a $op $b };
}
macro_rules! same {
    ($($t:tt)*) => { $($t)* };
}
macro_rules! body {
    ($b:tt) => {
        fn made() -> i64 $b
    };
}
fn add(a: i64, b: i64) -> i64 {
    a + b
}
body!({
    let x = 3;
    x * x
});
fn main() {
    p(count!());
    p(count!(a b c));
    p(count!((a b c) [d e] { f }));
    p(count!(a.b(c, d) + 1));
    p(count!(-1));
    p(count!(1u8 0xffu64 b'x' "a b c" b"d" 'e'));
    p(count!('a 'static));
    p(count!(-> => <= >= == != && || .. ..= ::));
    p(count!(+= -= *= /= %= ^= &= |= << >> <<= >>=));
    p(count!(+ - * / % ^ & | ! = < > @ . , ; : # ? ~ $));
    p(count!(self Self crate super _ struct true));
    nl();
    // Spaces between two operator characters separate them; without spaces the longest one wins.
    p(count!(& & | | < < - >));
    p(count!(&&& ||| <<< -->));
    p(count!(a::b<c<d>>));
    p(count!(/* a comment */ x // and another
        y));
    nl();
    p(first!((1 + 2) (3 + 4)) * 2);
    p(first!([5, 6] 7)[1]);
    p(second!(+ { 8 } -));
    p(10 - second!(- 1 2));
    nl();
    p(apply!(add(3, 4)));
    p(apply!(add (apply!(add(1, 2)), 4)));
    p(infix!(3 * 4));
    p(infix!((1 + 1) << 5));
    p(infix!((1 + 1) == 2) as i64);
    p(same!(1 + 2 * 3 - same!(4)));
    p(same!(1 + 2) * 3);
    p(made());
    s(first!("text" "other"));
    nl();
}
