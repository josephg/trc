// SPEC 1. Calls with `()`, `[]` and `{}` as statements, operands and tails; arms are tried in order; a macro and a fn
// may share a name.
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

macro_rules! answer {
    () => {
        42
    };
}
macro_rules! show {
    () => { nl() };
    (twice $e:expr) => { { p($e); p($e) } };
    ($e:expr) => { p($e) };
    ($a:expr, $b:expr) => { { p($a); p($b); } };
}
// Delimiters of matcher and transcriber are free, and mean nothing.
macro_rules! round (
    ($e:expr) => ( $e + 1 );
    [$e:expr, $f:expr] => [ $e * $f ];
);
macro_rules! square [
    { $e:expr } => { [$e, $e] }
];
macro_rules! nothing {
    ($($t:tt)*) => {};
}
fn answer() -> i64 {
    7
}
fn tail() -> i64 {
    answer! {}
}
fn tail_block() -> i64 {
    let a = answer![];
    { answer!() + a }
}
fn main() {
    show!(answer!());
    show!(answer());
    show![answer![] + answer()];
    show! { answer! {} - 2 }
    show!();
    show!(twice tail());
    show!(tail_block(), 5);
    show!();
    show!(round!(4));
    show!(round![4, 5]);
    show!(round! { 6, 7 });
    let sq = square!(9);
    show!(sq[0] + sq[1]);
    show!(square![3][1]);
    show!(square! { 2 }.len() as i64);
    show!();
    nothing!();
    nothing!(what ever => { 1 2 [ 3 ] } $ # ' ' "text" 'a 0x1f);
    nothing! { fn if else ; ;; } nothing![]; nothing! {}
    // Two statements: a call with braces ends its statement like a block does.
    show! { 1 } -3;
    show!(1 - 3);
    let twice = 6;
    show!(twice);
    show!(twice + 1);
    show!();
}
