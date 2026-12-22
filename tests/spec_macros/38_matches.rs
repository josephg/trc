// `matches!`: guards, or-patterns, bindings, references, temporaries, as a condition and in closures and macros.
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

enum E {
    A,
    B(i64),
    C { x: u8, y: (i64, bool) },
}
enum Opt<T> {
    None,
    Some(T),
}
macro_rules! count {
    ($a:expr, $($p:tt)+) => {{
        let mut n = 0;
        for i in 0..$a.len() {
            if matches!($a[i], $($p)+) {
                n += 1;
            }
        }
        n
    }};
}
macro_rules! predicates {
    ($($f:ident: $t:ty => $p:pat $(if $g:expr)?,)*) => {
        $(
            fn $f(x: &$t) -> bool {
                matches!(x, $p $(if $g)?)
            }
        )*
    };
}
predicates! {
    is_a: E => E::A,
    is_big: E => E::B(n) if *n > 10,
    is_flagged: E => E::C { y: (_, true), .. } | E::B(0),
    is_letter: u8 => b'a'..=b'z' | b'A'..=b'Z' | b'_',
}
fn b(x: bool) {
    p(x as i64);
}
fn next(n: &mut i64) -> i64 {
    *n += 1;
    *n
}
impl E {
    fn has_x(&self) -> bool {
        matches!(self, E::C { x, .. } if *x > 0 && !matches!(x, 9))
    }
}
fn main() {
    let v = [E::A, E::B(0), E::B(11), E::C { x: 1, y: (2, true) }, E::C { x: 9, y: (2, false) }];
    p(count!(v, E::A));
    p(count!(v, E::B(_)));
    p(count!(v, E::B(1..=20) | E::C { .. }));
    p(count!(v, E::C { x, .. } if x > 5));
    nl();
    for i in 0..v.len() {
        b(is_a(&v[i]));
        b(is_big(&v[i]));
        b(is_flagged(&v[i]));
        b(v[i].has_x());
    }
    nl();
    b(is_letter(&b'_'));
    b(is_letter(&b'5'));
    b(!matches!(5, 1 | 2));
    b(matches!(5, 5) && matches!('x', 'a'..='z'));
    b(matches!((1, 'c'), (1 | 2, 'a' | 'c'),));
    let mut n = 0;
    b(matches!(next(&mut n), 1));
    b(matches!(next(&mut n), 1));
    p(n);
    let x = 7;
    // A binding of the pattern, not the outer `x`.
    b(matches!(3, x if x < 5));
    b(matches!(3, y if y > x));
    p(if matches!(Opt::Some(&x), Opt::Some(7)) { 1 } else { 2 });
    b(matches!(Opt::<u8>::None, Opt::Some(_)));
    let f = |o: &Opt<i64>| matches!(o, Opt::Some(k) if *k == x);
    b(f(&Opt::Some(7)));
    b(f(&Opt::Some(8)));
    while matches!(n, 0..=4) {
        n += 1;
    }
    p(n);
    nl();
}
