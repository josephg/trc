// Recursive macros: folds, reversal, a base-2 converter; 100 levels deep (rustc's limit is 128).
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

macro_rules! max {
    ($x:expr) => { $x };
    ($x:expr, $($y:expr),+) => {{
        let (a, b) = ($x, max!($($y),+));
        if a > b { a } else { b }
    }};
}
macro_rules! fold_left {
    ($f:ident; $acc:expr;) => { $acc };
    ($f:ident; $acc:expr; $x:expr $(, $y:expr)*) => { fold_left!($f; $f($acc, $x); $($y),*) };
}
macro_rules! fold_right {
    ($f:ident; $z:expr;) => { $z };
    ($f:ident; $z:expr; $x:expr $(, $y:expr)*) => { $f($x, fold_right!($f; $z; $($y),*)) };
}
macro_rules! reverse {
    ([] $($r:expr),*) => { [$($r),*] };
    ([$h:expr $(, $t:expr)*] $($r:expr),*) => { reverse!([$($t),*] $h $(, $r)*) };
}
macro_rules! binary {
    (@ $acc:expr;) => { $acc };
    (@ $acc:expr; 0 $($t:tt)*) => { binary!(@ $acc * 2; $($t)*) };
    (@ $acc:expr; 1 $($t:tt)*) => { binary!(@ $acc * 2 + 1; $($t)*) };
    ($($t:tt)*) => { binary!(@ 0i64; $($t)*) };
}
macro_rules! depth {
    () => { 0i64 };
    ($a:tt $($t:tt)*) => { 1 + depth!($($t)*) };
}
macro_rules! even {
    () => { 1 };
    ($a:tt $($t:tt)*) => { odd!($($t)*) };
}
macro_rules! odd {
    () => { 0 };
    ($a:tt $($t:tt)*) => { even!($($t)*) };
}
macro_rules! nest {
    ($t:ty;) => { $t };
    ($t:ty; + $($r:tt)*) => { nest!((u8, $t); $($r)*) };
}
fn sub(a: i64, b: i64) -> i64 {
    a - b
}
fn noisy(a: i64) -> i64 {
    p(a);
    a
}
fn main() {
    p(max!(3));
    p(max!(3, 9, 4));
    p(max!(noisy(1), noisy(7), noisy(5)));
    nl();
    p(fold_left!(sub; 100; 1, 2, 3));
    p(fold_right!(sub; 100; 1, 2, 3));
    let r = reverse!([1, 2 + 2, 3]);
    p(r[0] * 100 + r[1] * 10 + r[2]);
    p(binary!(1 0 1 1 0));
    p(binary!());
    nl();
    p(even!(a b c d));
    p(even!(a b c));
    p(core::mem::size_of::<nest!(u8; + + + +)>() as i64);
    p(depth!(
        1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0
        1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0
    ));
    nl();
}
