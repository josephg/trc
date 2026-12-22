// Callbacks: a macro calls one it is given by name or path, or hands its list to several.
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

macro_rules! with_ops {
    ($m:ident) => {
        $m! {
            Add add 1 (a, b) a + b;
            Sub sub 2 (a, b) a - b;
            Mul mul 3 (a, b) a * b;
        }
    };
    ($m:ident $($pre:tt)+) => {
        $m! { [$($pre)+] Add, Sub, Mul }
    };
}
macro_rules! make_enum {
    ($($v:ident $f:ident $n:literal ($a:ident, $b:ident) $e:expr;)*) => {
        #[derive(Clone, Copy)]
        enum Op { $($v = $n),* }
    };
}
macro_rules! make_fns {
    ($($v:ident $f:ident $n:literal ($a:ident, $b:ident) $e:expr;)*) => {
        $(fn $f($a: i64, $b: i64) -> i64 { $e })*
    };
}
macro_rules! make_apply {
    ($($v:ident $f:ident $n:literal ($a:ident, $b:ident) $e:expr;)*) => {
        impl Op {
            fn apply(self, x: i64, y: i64) -> i64 {
                match self { $(Op::$v => $f(x, y)),* }
            }
        }
    };
}
macro_rules! list {
    ([$t:ident $n:ident] $($v:ident),*) => {
        const $n: &[$t] = &[$($t::$v),*];
    };
}
with_ops!(make_enum);
with_ops!(make_fns);
with_ops!(make_apply);
with_ops!(list Op OPS);
macro_rules! call {
    ($($m:ident)::+, $($a:tt)*) => { $($m)::+!($($a)*) };
}
macro_rules! twice {
    ($m:ident! $a:tt) => { $m! $a + $m! $a };
}
macro_rules! compose {
    ($x:expr;) => { $x };
    ($x:expr; $m:ident $($r:ident)*) => { compose!($m!($x); $($r)*) };
}
macro_rules! inc {
    ($e:expr) => { $e + 1 };
}
macro_rules! dbl {
    ($e:expr) => { $e * 2 };
}
macro_rules! add3 {
    ($a:expr, $b:expr, $c:expr) => { $a + $b + $c };
}
// Continuation passing: the reversed list goes on to the next macro.
macro_rules! rev {
    ($k:ident [] $($r:tt)*) => { $k!($($r)*) };
    ($k:ident [$h:tt $($t:tt)*] $($r:tt)*) => { rev!($k [$($t)*] $h $($r)*) };
}
macro_rules! digits_of {
    ($($d:literal)*) => { { let mut t = 0i64; $(t = t * 10 + $d;)* t } };
}
#[macro_export]
macro_rules! exported {
    ($a:expr) => { $a * 1000 };
}
fn main() {
    for i in 0..OPS.len() {
        p(OPS[i].apply(6, 3));
        p(OPS[i] as i64);
    }
    nl();
    p(call!(inc, 4));
    p(call!(crate::exported, 4 + 1));
    p(call!(add3, 1, 2, 3));
    p(twice!(add3!(1, 2, 3)));
    p(twice!(dbl![5]));
    p(compose!(3; inc dbl dbl inc));
    p(compose!(3;));
    p(rev!(digits_of [1 2 3 4]));
    nl();
}
