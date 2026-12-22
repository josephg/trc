// SPEC 11.4. Fn items satisfy Fn, FnMut and FnOnce bounds as types of size zero, also as paths of all kinds.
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

fn size<T>(_: &T) -> i64 {
    core::mem::size_of::<T>() as i64
}
fn map<T: Copy, U, F: Fn(T) -> U>(v: &[T], f: F) -> [U; 2] {
    [f(v[0]), f(v[1])]
}
fn once<T, F: FnOnce(T) -> T>(t: T, f: F) -> T {
    f(t)
}
fn muts<F: FnMut(&mut i64)>(x: &mut i64, mut f: F) {
    f(x);
    f(x);
}
fn dbl(x: i64) -> i64 {
    x * 2
}
fn wide(x: u8) -> i64 {
    x as i64 + 1000
}
fn up(x: &mut i64) {
    *x += 3;
}
fn id<T>(t: T) -> T {
    t
}
fn conv<A: Into2<B>, B>(a: A) -> B {
    a.into2()
}
trait Into2<B> {
    fn into2(self) -> B;
    fn twice(self) -> B;
}
impl Into2<i64> for u8 {
    fn into2(self) -> i64 {
        self as i64
    }
    fn twice(self) -> i64 {
        self as i64 * 2
    }
}
impl Into2<i64> for bool {
    fn into2(self) -> i64 {
        self as i64 + 50
    }
    fn twice(self) -> i64 {
        5
    }
}
trait Zero {
    fn zero() -> Self;
    fn plus(&self, d: i64) -> i64;
}
impl Zero for i64 {
    fn zero() -> i64 {
        10
    }
    fn plus(&self, d: i64) -> i64 {
        *self + d
    }
}
fn start<R, F: Fn() -> R>(f: F) -> R {
    f()
}
fn generic<T: Zero>() -> i64 {
    let z = start(T::zero);
    call2(&z, 5, T::plus)
}
fn call2<T, F: Fn(&T, i64) -> i64>(t: &T, d: i64, f: F) -> i64 {
    f(t, d)
}
#[derive(Clone, Copy)]
struct W(i64);
#[derive(Clone, Copy)]
enum E {
    A(i64),
    B(i64, u8),
}
impl W {
    const UNIT: W = W(1);
    fn get(self) -> i64 {
        self.0
    }
    fn add(&self, d: i64) -> i64 {
        self.0 + d
    }
}
struct Cell<T> {
    t: T,
}
impl<T: Copy> Cell<T> {
    fn new(t: T) -> Self {
        Cell { t }
    }
    fn get(&self) -> T {
        self.t
    }
}
fn show(v: [i64; 2]) {
    p(v[0]);
    p(v[1]);
}
fn main() {
    let f = dbl;
    p(f(4));
    p(size(&f));
    p(size(&id::<i64>));
    show(map(&[1i64, 2], dbl));
    show(map(&[1u8, 2], wide));
    show(map(&[3i64, 4], id));
    p(once(5, f) + once(6, id));
    let mut n = 1;
    muts(&mut n, up);
    p(n);
    nl();
    show(map(&[1u8, 2], conv::<u8, i64>));
    show(map(&[true, false], conv));
    show(map(&[7u8, 8], Into2::twice));
    show(map(&[7u8, 8], <u8 as Into2<i64>>::into2));
    p(generic::<i64>());
    nl();
    let w = map(&[4i64, 5], W);
    p(w[1].0);
    show(map(&w, W::get));
    p(call2(&w[0], 9, W::add) + W::UNIT.0);
    match map(&[6i64, 7], E::A)[1] {
        E::A(x) => p(x),
        E::B(..) => {}
    }
    let b = E::B;
    match b(1, 2) {
        E::B(x, y) => p(x * 10 + y as i64),
        E::A(_) => {}
    }
    let c = map(&[8u8, 9], Cell::new);
    p(c[0].get() as i64 * 10 + Cell::get(&c[1]) as i64);
    p(start(i64::zero));
    // Stored where a type parameter stands for the fn.
    let c = Cell::new(dbl);
    p((c.t)(21));
    p((c.get())(22));
    p(size(&c));
    nl();
}
