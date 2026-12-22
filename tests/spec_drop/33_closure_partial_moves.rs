// SPEC 11.4 and 11.5. What a body does not move out of its captures drops at its end, on every way out.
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

struct S {
    a: D,
    b: D,
}
impl D {
    fn val(&self) -> i64 {
        self.0
    }
}
fn eat(_d: D) {
    put(b'e');
}
fn once<R, F: FnOnce() -> R>(f: F) -> R {
    let r = f();
    put(b';');
    r
}
fn once_with<F: FnOnce(i64) -> i64>(k: i64, f: F) -> i64 {
    f(k)
}
fn run(k: i64) -> i64 {
    let a = D(1);
    let b = D(2);
    let c = D(3);
    let g = D(4);
    let f = move |k: i64| {
        let _l = D(5);
        if k == 0 {
            return a.val();
        }
        if k == 1 {
            eat(b);
            return 1;
        }
        let r = c;
        if k == 2 {
            return r.0;
        }
        eat(a);
        r.0 * 10
    };
    let r = once_with(k, f);
    put(b'.');
    r + g.0
}
fn part() {
    let s = S { a: D(10), b: D(11) };
    // One field is moved in, the other is borrowed.
    let f = || {
        eat(s.a);
        s.b.0
    };
    p(once(f));
    put(b'.');
    p(s.b.0);
}
fn all() {
    let s = S { a: D(12), b: D(13) };
    let f = move || {
        eat(s.a);
        s.b.val()
    };
    p(once(f));
    put(b'.');
}
fn tuple() {
    let t = (D(14), (D(15), D(16)));
    let d = once(|| t.1 .0);
    put(b'.');
    p(d.0);
    let (x, (_, z)) = t;
    p(x.0 + z.0);
}
fn mutable() {
    // Replaced on every call, dropped with the closure.
    let mut cur = D(20);
    let mut f = move |n: i64| {
        let old = cur.0;
        cur = D(n);
        old
    };
    p(f(21));
    p(f(22));
    put(b'.');
    let mut last = D(30);
    let mut g = |n: i64| last = D(n);
    g(31);
    g(32);
    put(b'.');
    p(last.0);
}
fn nested() {
    let a = D(40);
    let b = D(41);
    let r = once(move || {
        let c = D(42);
        once(move || {
            put(b'(');
            b.val() + c.val()
        }) + a.val()
    });
    p(r);
}
fn main() {
    for k in 0..4 {
        p(run(k));
        nl();
    }
    part();
    nl();
    all();
    nl();
    tuple();
    nl();
    mutable();
    nl();
    nested();
    nl();
}
