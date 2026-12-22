// `lifetime` arguments, as lifetimes and as labels.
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

macro_rules! borrowed {
    ($n:ident<$($l:lifetime),+> { $($f:ident: $fl:lifetime $t:ty),* }) => {
        #[derive(Clone, Copy)]
        struct $n<$($l),+> {
            $($f: &$fl $t),*
        }
        impl<$($l),+> $n<$($l),+> {
            fn sum(&self) -> i64 {
                0 $(+ *self.$f)*
            }
        }
    };
}
macro_rules! pick {
    ($f:ident, $l:lifetime, $c:tt) => {
        fn $f<$l>(a: &$l i64, b: &$l i64) -> &$l i64 {
            if *a $c *b { a } else { b }
        }
    };
}
macro_rules! named_loop {
    ($l:lifetime: $b:block) => {
        $l: loop $b
    };
}
macro_rules! exit {
    ($l:lifetime) => {
        break $l
    };
    ($l:lifetime, $e:expr) => {
        break $l $e
    };
}
macro_rules! next {
    ($($l:lifetime)?) => {
        continue $($l)?
    };
}
macro_rules! kind {
    ('a) => { 1 };
    ('static) => { 2 };
    ($l:lifetime) => { 3 };
    ($c:literal) => { 4 };
}
macro_rules! pass {
    ($l:lifetime) => {
        kind!($l)
    };
}
borrowed!(Two<'a, 'b> { x: 'a i64, y: 'b i64 });
pick!(smaller, 'x, <);
pick!(larger, 'x, >);
fn main() {
    let a = 3;
    let t;
    {
        let b = 4;
        t = Two { x: &a, y: &b }.sum();
    }
    p(t);
    p(*smaller(&a, &t));
    p(*larger(&a, &t));
    nl();
    let mut n = 0;
    let r = named_loop!('outer: {
        n += 1;
        'inner: loop {
            n += 10;
            if n % 3 == 0 {
                exit!('outer, n * 2);
            }
            if n > 40 {
                exit!('inner);
            }
            next!('outer);
        }
        n += 100;
    });
    p(r);
    p(n);
    let mut odd = 0;
    'all: for i in 0..10 {
        for j in 0..3 {
            if (i + j) % 2 == 0 {
                next!();
            }
            if j == 2 {
                next!('all);
            }
            odd += 1;
        }
    }
    p(odd);
    nl();
    p(kind!('a));
    p(kind!('static));
    p(kind!('b));
    p(kind!('b'));
    p(kind!('a'));
    p(pass!('a));
    p(pass!('c));
    nl();
}
