// SPEC 11.4 and 11.5. Closures that own something, called through Fn, FnMut and FnOnce.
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
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

impl D {
    fn val(&self) -> i64 {
        self.0
    }
}
fn by_ref<F: Fn(i64) -> i64>(f: &F) -> i64 {
    f(1) + f(2)
}
fn by_fn<F: Fn(i64) -> i64>(f: F) -> i64 {
    let r = f(1);
    put(b'f');
    r
}
fn by_mut<F: FnMut(i64) -> i64>(mut f: F) -> i64 {
    f(1);
    let r = f(2);
    put(b'm');
    r
}
fn by_once<F: FnOnce(i64) -> i64>(f: F) -> i64 {
    let _g = D(90);
    let r = f(3);
    put(b'o');
    r
}
fn sometimes<F: FnOnce() -> D>(c: bool, f: F) -> i64 {
    let _g = D(91);
    if c {
        let d = f();
        put(b'c');
        return d.0;
    }
    put(b'n');
    0
}
fn apply<A, R, F: FnOnce(A) -> R>(a: A, f: F) -> R {
    f(a)
}
struct Later<F> {
    f: F,
    d: D,
}
impl<F: FnOnce(i64) -> i64> Later<F> {
    fn run(self) -> i64 {
        (self.f)(self.d.0)
    }
}
struct Task<F: Fn() -> i64> {
    f: F,
}
impl<F: Fn() -> i64> Drop for Task<F> {
    fn drop(&mut self) {
        put(b'T');
        p((self.f)());
    }
}
fn maker(d: D, n: i64) -> Task<fn() -> i64> {
    p(d.0 + n);
    Task { f: || 7 }
}
fn main() {
    let d = D(1);
    let f = move |x| d.val() + x;
    p(by_ref(&f));
    put(b'.');
    p(by_fn(f));
    nl();
    let d = D(2);
    p(by_mut(move |x| d.val() * x));
    nl();
    // Fn, but called through FnOnce: the closure drops after the call.
    let d = D(3);
    p(by_once(move |x| d.val() * x));
    let mut d = D(4);
    p(by_once(move |x| {
        d = D(d.0 + x);
        d.0
    }));
    let d = D(5);
    // Moves its capture out.
    p(by_once(move |x| {
        let e = d;
        put(b'e');
        e.0 * x
    }));
    p(by_once(|x| x));
    nl();
    let d = D(6);
    p(sometimes(true, || d));
    let d = D(7);
    p(sometimes(false, || d));
    p(sometimes(true, || D(8)));
    nl();
    // Owned arguments and results.
    let r = apply(D(10), |d| D(d.0 + 1));
    put(b'.');
    p(r.0);
    let r = apply((D(12), D(13)), |(_, b)| b);
    put(b'.');
    p(r.0);
    apply(D(14), |_| put(b'i'));
    apply(D(15), |_d| put(b'j'));
    apply(D(16), |_| D(17));
    nl();
    let k = D(20);
    let l = Later { f: move |x| x + k.val(), d: D(21) };
    p(l.run());
    let k = D(22);
    let l = Later { d: D(23), f: move |x: i64| x + k.val() };
    p(l.d.0);
    {
        let _m = l;
        put(b'.');
    }
    nl();
    {
        let k = D(30);
        let _t = Task { f: move || k.val() };
        let _u = maker(D(31), 1);
        put(b'.');
    }
    nl();
    // Called at once.
    let k = D(40);
    let r = (move |x: i64| x + k.val())(1);
    put(b'.');
    p(r);
    let k = D(41);
    p((|| k)().0);
    nl();
}
