// Push-down accumulation: the result is collected in an argument and written out at the end, since a macro cannot
// produce half an item or a bare list.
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

macro_rules! make_struct {
    // Fields without a type get the last default.
    (@ $n:ident [$($done:tt)*] [$($init:tt)*] $d:ty;) => {
        struct $n { $($done)* }
        impl $n {
            fn new() -> $n { $n { $($init)* } }
        }
    };
    (@ $n:ident [$($done:tt)*] [$($init:tt)*] $d:ty; $f:ident: $t:ty = $e:expr, $($rest:tt)*) => {
        make_struct!(@ $n [$($done)* $f: $t,] [$($init)* $f: $e,] $d; $($rest)*);
    };
    (@ $n:ident [$($done:tt)*] [$($init:tt)*] $d:ty; $f:ident = $e:expr, $($rest:tt)*) => {
        make_struct!(@ $n [$($done)* $f: $d,] [$($init)* $f: $e,] $d; $($rest)*);
    };
    ($n:ident default $d:ty { $($body:tt)* }) => {
        make_struct!(@ $n [] [] $d; $($body)*);
    };
}
macro_rules! make_match {
    (@ $x:expr; [$($arms:tt)*]) => { match $x { $($arms)* _ => -1 } };
    (@ $x:expr; [$($arms:tt)*] $a:literal to $b:literal is $r:expr; $($rest:tt)*) => {
        make_match!(@ $x; [$($arms)* $a..=$b => $r,] $($rest)*)
    };
    (@ $x:expr; [$($arms:tt)*] $a:literal is $r:expr; $($rest:tt)*) => {
        make_match!(@ $x; [$($arms)* $a => $r,] $($rest)*)
    };
    ($x:expr; $($rest:tt)*) => { make_match!(@ $x; [] $($rest)*) };
}
macro_rules! sorted_pairs {
    (@ [$($a:tt)*] [$($b:tt)*];) => { ([$($a)*], [$($b)*]) };
    (@ [$($a:tt)*] [$($b:tt)*]; a $e:tt $($r:tt)*) => { sorted_pairs!(@ [$($a)* $e,] [$($b)*]; $($r)*) };
    (@ [$($a:tt)*] [$($b:tt)*]; b $e:tt $($r:tt)*) => { sorted_pairs!(@ [$($a)*] [$($b)* $e,]; $($r)*) };
    ($($r:tt)*) => { sorted_pairs!(@ [] []; $($r)*) };
}
macro_rules! make_fn {
    (@ $f:ident ($($ps:tt)*) ($($sum:tt)*)) => {
        fn $f($($ps)*) -> i64 { $($sum)* }
    };
    (@ $f:ident ($($ps:tt)*) ($($sum:tt)*) $a:ident * $k:literal $($r:tt)*) => {
        make_fn!(@ $f ($($ps)* $a: i64,) ($($sum)* + $a * $k) $($r)*);
    };
    (@ $f:ident ($($ps:tt)*) ($($sum:tt)*) small $a:ident $($r:tt)*) => {
        make_fn!(@ $f ($($ps)* $a: u8,) ($($sum)* + $a as i64) $($r)*);
    };
    ($f:ident $($r:tt)*) => { make_fn!(@ $f () (0) $($r)*); };
}
make_struct!(Config default i64 { width = 80, tag: u8 = b'c', height = 25, pair: (i64, i64) = (1, 2), });
make_struct!(Empty default i64 {});
make_fn!(weigh x * 2 small y z * 100);
make_fn!(nothing);
fn grade(n: i64) -> i64 {
    make_match!(n; 0 is 100; 1 to 5 is n * 10; 6 is { p(0); 7 }; 7 to 9 is 8;)
}
fn main() {
    let c = Config::new();
    p(c.width * c.height + c.tag as i64 + c.pair.1);
    let _e = Empty::new();
    p(core::mem::size_of::<Empty>() as i64);
    nl();
    p(grade(0));
    p(grade(3));
    p(grade(6));
    p(grade(9));
    p(grade(10));
    nl();
    let q = sorted_pairs!(a 1 b 2 b 3 a 4 b 5);
    p(q.0.len() as i64 * 10 + q.1.len() as i64);
    p(q.0[1] + q.1[2]);
    p(weigh(1, 2, 3));
    p(nothing());
    nl();
}
