// SPEC 11.4. Calls through references to closures, fn items and fn pointers, and references as Fn values.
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

fn shared<F: Fn(i64) -> i64>(f: &F) -> i64 {
    f(1) + (*f)(2) + (&f)(3)
}
fn unique<F: FnMut(i64) -> i64>(f: &mut F) -> i64 {
    f(1);
    (*f)(2)
}
fn pass_on<F: FnMut(i64) -> i64>(f: &mut F, depth: i64) -> i64 {
    // Passed on as the same reference type, so there is one instance only.
    if depth == 0 {
        f(0)
    } else {
        f(depth) + pass_on(f, depth - 1)
    }
}
fn value<F: FnMut(i64) -> i64>(mut f: F) -> i64 {
    f(10) + f(20)
}
fn fixed<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(100)
}
struct Holder<'a, F> {
    f: &'a F,
    n: i64,
}
impl<'a, F: Fn(i64) -> i64> Holder<'a, F> {
    fn go(&self) -> i64 {
        (self.f)(self.n) + shared(self.f)
    }
}
struct Mutable<'a, F> {
    f: &'a mut F,
}
impl<'a, F: FnMut(i64) -> i64> Mutable<'a, F> {
    fn go(&mut self, x: i64) -> i64 {
        (self.f)(x);
        value(&mut *self.f)
    }
}
fn dbl(x: i64) -> i64 {
    x * 2
}
fn main() {
    let k = 100;
    let f = |x| x + k;
    p(shared(&f));
    p(shared(&dbl));
    let q: fn(i64) -> i64 = dbl;
    p(shared(&q));
    p(fixed(&f));
    p(fixed(&&f));
    p(fixed(&q));
    let r = &f;
    let rr = &r;
    p(r(1) + rr(2));
    p(Holder { f: &f, n: 7 }.go());
    p(Holder { f: r, n: 8 }.go());
    nl();
    let mut n = 0;
    let mut g = |x| {
        n = n * 2 + x;
        n
    };
    p(unique(&mut g));
    p(pass_on(&mut g, 3));
    p(value(&mut g));
    p(value(&mut &mut g));
    p(Mutable { f: &mut g }.go(1));
    {
        let m = &mut g;
        m(1);
        p(m(2));
    }
    p(g(0));
    p(n);
    nl();
    // An array and a tuple of references to closures of one type.
    let mk = |a: i64| move |x: i64| x * a;
    let (a, b) = (mk(3), mk(4));
    let v = [&a, &b, &a];
    let mut t = 0;
    for i in 0..v.len() {
        t = t * 100 + v[i](5);
    }
    p(t);
    let t = (&a, &b);
    p((t.1)(6));
    nl();
}
