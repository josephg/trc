// SPEC 11.3. Associated consts: required, provided, overridden, built from others, in patterns' place of values
// and in array lengths.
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

trait Size {
    const N: usize;
    const BASE: i64 = 10;
    const ALL: i64 = Self::BASE * 2 + 1;
    const NAME: &'static str = "none";
}
struct A;
struct B;
struct W<T>(T);
impl Size for A {
    const N: usize = 3;
}
impl Size for B {
    const N: usize = <A as Size>::N + 1;
    const BASE: i64 = 5;
    const NAME: &'static str = "bee";
}
impl<T: Size> Size for W<T> {
    const N: usize = T::N * 2;
    const ALL: i64 = T::ALL - T::BASE;
}
const TOTAL: usize = A::N + <W<B> as Size>::N;
static TABLE: [i64; <B as Size>::N] = [1, 2, 3, 4];
struct Hold {
    items: [u8; W::<A>::N],
}
fn show<T: Size>() {
    p(T::N as i64);
    p(T::BASE);
    p(T::ALL);
    p(T::NAME.len() as i64);
    nl();
}
fn main() {
    show::<A>();
    show::<B>();
    show::<W<B>>();
    show::<W<W<A>>>();
    p(TOTAL as i64);
    p(TABLE.len() as i64);
    let h = Hold { items: [7; <W<A> as Size>::N] };
    p(h.items.len() as i64);
    let mut local = [0i64; A::N];
    local[A::N - 1] = A::BASE;
    p(local[0] + local[2]);
    // An inherent const wins.
    p(C::N as i64);
    p(<C as Size>::N as i64);
    nl();
}
struct C;
impl C {
    const N: u8 = 200;
}
impl Size for C {
    const N: usize = 1;
}
