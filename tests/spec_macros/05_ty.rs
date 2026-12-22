// `ty` arguments: primitives, references, arrays, tuples, fn pointers and paths with arguments, and everything a type
// can stand in.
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

trait Zero {
    const NAME: i64;
    fn zero() -> Self;
}
macro_rules! zero {
    ($($t:ty => $z:expr, $n:expr;)*) => {
        $(
            impl Zero for $t {
                const NAME: i64 = $n;
                fn zero() -> $t {
                    $z
                }
            }
        )*
    };
}
#[derive(Clone, Copy)]
struct Pair<A, B> {
    a: A,
    b: B,
}
zero! {
    i64 => 1, 100;
    u8 => 2, 101;
    (i64, u8) => (3, 4), 102;
    [i64; 3] => [5, 6, 7], 103;
    &'static str => "eight", 104;
    Pair<i64, Pair<u8, u8>> => Pair { a: 9, b: Pair { a: 10, b: 11 } }, 105;
    fn(i64) -> i64 => twice, 106;
}
fn twice(x: i64) -> i64 {
    x * 2
}
macro_rules! size {
    ($t:ty) => {
        core::mem::size_of::<$t>() as i64
    };
}
macro_rules! max_of {
    ($t:ty) => {
        <$t>::MAX as i64
    };
}
macro_rules! zero_of {
    ($t:ty) => {
        <$t as Zero>::zero()
    };
}
macro_rules! name_of {
    ($t:ty) => {
        <$t>::NAME
    };
}
macro_rules! alias {
    ($n:ident = $t:ty) => {
        type $n = $t;
    };
}
macro_rules! wrapper {
    ($n:ident($t:ty)) => {
        struct $n<'a> {
            all: &'a [$t],
            one: *const $t,
        }
        fn first(x: &$n) -> $t {
            let _last: &$t = &x.all[x.all.len() - 1];
            unsafe { *x.one }
        }
    };
}
alias!(Two = (i64, i64));
wrapper!(Holder(Two));
fn main() {
    p(size!(u8));
    p(size!((i64, i64)));
    p(size!([u16; 5]));
    p(size!(&'static [u8]));
    p(size!(Pair<Pair<u8, u8>, u8>));
    p(size!(Pair<Pair<u8, u8>, Pair<u8, u8>>));
    nl();
    p(max_of!(u8));
    p(max_of!(i32));
    p(max_of!(u8) + max_of!(i16) * 2);
    nl();
    p(zero_of!(i64) + zero_of!(u8) as i64);
    let t = zero_of!((i64, u8));
    p(t.0 + t.1 as i64);
    p(zero_of!([i64; 3])[2]);
    p(zero_of!(&'static str).len() as i64);
    let q = zero_of!(Pair<i64, Pair<u8, u8>>);
    p(q.a + q.b.a as i64 * q.b.b as i64);
    let f = zero_of!(fn(i64) -> i64);
    p(f(21));
    nl();
    p(name_of!(i64) + name_of!((i64, u8)));
    p(name_of!([i64; 3]) * 2 - name_of!(fn(i64) -> i64));
    nl();
    let all: [Two; 2] = [(1, 2), (3, 4)];
    let h = Holder { all: &all, one: &all[1] };
    p(first(&h).0);
    nl();
}
