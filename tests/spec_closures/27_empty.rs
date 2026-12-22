// SPEC 11.4. Closures without size, without parameters, without results, never called, and called where they
// are made.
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
fn drop_it<F: FnOnce()>(_f: F) {}
fn go<F: FnOnce()>(f: F) {
    f()
}
fn unit<R, F: Fn(()) -> R>(f: F) -> R {
    f(())
}
struct Empty;
struct Both<F, G> {
    f: F,
    g: G,
    n: i64,
}
fn main() {
    let f = || {};
    f();
    go(f);
    go(&f);
    p(size(&f));
    p(size(&[f; 4]));
    let e = Empty;
    let u = ();
    let g = move || (e, u).1;
    g();
    let mut n = 0;
    drop_it(|| p(99));
    let _never = |x: i64| p(x);
    go(|| n += 1);
    (|| n += 10)();
    (|x| n += x)(100);
    p(n);
    p(unit(|_| 5));
    p(unit(|()| 6));
    p((|| 7)());
    p((move || n + 1)());
    p((|| -> i64 { 8 })());
    p({ |x: i64| x + 1 }(8));
    let b = Both { f: |x: i64| x + 1, g: || (), n: 4 };
    p(size(&b));
    (b.g)();
    p((b.f)(b.n));
    p((|a: i64, b: i64,| a - b)(3, 4,));
    let z = (|| Empty)();
    p(size(&z));
    nl();
}
