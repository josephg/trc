// SPEC 11.5 and 11.2. One generic body, with types that need dropping and types that do not.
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

struct Pair<A, B> {
    a: A,
    b: B,
}
enum Opt<T> {
    None,
    Some(T),
}
#[derive(Clone, Copy)]
struct P2 {
    x: i64,
    y: i64,
}
impl<A, B> Pair<A, B> {
    fn new(a: A, b: B) -> Pair<A, B> {
        Pair { a, b }
    }
    fn swap(self) -> Pair<B, A> {
        Pair { a: self.b, b: self.a }
    }
    fn first(self) -> A {
        put(b'1');
        self.a
    }
    fn set_b(&mut self, b: B) {
        self.b = b;
        put(b'=');
    }
}
impl<T> Opt<T> {
    fn or(self, other: T) -> T {
        match self {
            Opt::Some(v) => v,
            Opt::None => other,
        }
    }
    fn is_some(&self) -> bool {
        match self {
            Opt::Some(_) => true,
            Opt::None => false,
        }
    }
    fn take(&mut self) -> Opt<T> {
        unsafe {
            let q: *mut Opt<T> = self;
            let old = q.read();
            q.write(Opt::None);
            old
        }
    }
    fn replace(&mut self, v: T) {
        *self = Opt::Some(v);
    }
}
fn consume<T>(_x: T) {}
fn ignore<T>(_: T) {
    put(b'_');
}
fn cond<T>(c: bool, x: T, y: T) -> T {
    let z = if c { x } else { y };
    put(b'c');
    z
}
fn maybe<T>(c: bool, x: T) {
    if c {
        consume(x);
    }
    put(b'm');
}
fn thrice<T>(a: [T; 3]) -> usize {
    a.len()
}
fn last<T>(n: i64, first: T, f: fn(i64) -> T) -> T {
    let mut x = first;
    for i in 0..n {
        x = f(i);
    }
    x
}
fn mk(n: i64) -> D {
    D(n)
}
fn id(n: i64) -> i64 {
    n
}
fn main() {
    let q = Pair::new(D(1), 5u8).swap();
    p(q.a as i64);
    consume(q);
    let mut q = Pair::new(Pair::new(D(2), D(3)), Pair::new(1u8, D(4)));
    q.set_b(Pair::new(2, D(5)));
    let f = q.first();
    put(b'.');
    p(f.b.0);
    p(Pair::new(7i64, 8u8).first());
    nl();
    let o = Opt::Some(D(10));
    p(o.or(D(11)).0);
    p(Opt::None.or(D(12)).0);
    p(Opt::Some(1i64).or(2));
    let mut o = Opt::Some(D(13));
    let t = o.take();
    put(b'.');
    o.replace(D(14));
    o.replace(D(15));
    p(t.is_some() as i64);
    consume(t);
    let mut n = Opt::Some(P2 { x: 1, y: 2 });
    n.replace(P2 { x: 3, y: 4 });
    p(n.take().or(P2 { x: 0, y: 0 }).x);
    p(n.or(P2 { x: 5, y: 6 }).y);
    nl();
    ignore(D(20));
    ignore(6u8);
    ignore((D(21), 1u8, D(22)));
    p(cond(true, D(23), D(24)).0);
    p(cond(false, 1i64, 2));
    maybe(true, D(25));
    maybe(false, D(26));
    maybe(true, 1u8);
    maybe(false, &D(27));
    nl();
    p(thrice([D(30), D(31), D(32)]) as i64);
    p(thrice([1u8, 2, 3]) as i64);
    p(last(3, D(33), mk).0);
    p(last(3, 33, id));
    p(core::mem::size_of::<Pair<D, D>>() as i64 - 2 * core::mem::size_of::<D>() as i64);
    nl();
}
