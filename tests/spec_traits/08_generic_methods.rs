// SPEC 11.3. Generic methods in traits, in generic impls, with bounds on both sets of parameters.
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

trait Num {
    fn num(&self) -> i64;
}
impl Num for i64 {
    fn num(&self) -> i64 {
        *self
    }
}
impl Num for bool {
    fn num(&self) -> i64 {
        *self as i64
    }
}
trait Sink {
    fn put(&mut self, n: i64);
}
struct Total(i64);
struct Last(i64, i64);
impl Sink for Total {
    fn put(&mut self, n: i64) {
        self.0 += n;
    }
}
impl Sink for Last {
    fn put(&mut self, n: i64) {
        self.0 = n;
        self.1 += 1;
    }
}
trait Feed {
    fn feed<S: Sink>(&self, s: &mut S);
    // Provided, with a parameter of its own.
    fn feed_with<S, N>(&self, s: &mut S, n: N)
    where
        S: Sink,
        N: Num,
    {
        self.feed(s);
        s.put(n.num());
        self.feed::<S>(s);
    }
    fn make<N: Num>(n: N) -> Self;
}
impl Feed for i64 {
    fn feed<S: Sink>(&self, s: &mut S) {
        s.put(*self);
    }
    fn make<N: Num>(n: N) -> i64 {
        n.num() + 1
    }
}
struct Two<A, B> {
    a: A,
    b: B,
}
// The parameter has another name than in the trait.
impl<A: Feed, B: Feed + Num> Feed for Two<A, B> {
    fn feed<Q: Sink>(&self, s: &mut Q) {
        self.a.feed(s);
        s.put(self.b.num() * 2);
        self.b.feed(s);
    }
    fn make<N: Num>(n: N) -> Self {
        let k = n.num();
        Two { a: A::make(k), b: B::make(n) }
    }
}
// Generic methods of generic inherent impls.
impl<A: Num, B: Num> Two<A, B> {
    fn mix<C: Num, D>(&self, c: C, d: D) -> (i64, D) {
        (self.a.num() * 100 + self.b.num() * 10 + c.num(), d)
    }
    fn chain<C>(self, c: C) -> Two<B, C> {
        Two { a: self.b, b: c }
    }
}
trait Get<K> {
    fn get<D: Num>(&self, k: K, d: D) -> i64;
}
impl<A: Num> Get<bool> for Two<A, A> {
    fn get<D: Num>(&self, k: bool, d: D) -> i64 {
        if k { self.a.num() } else { self.b.num() * d.num() }
    }
}
fn main() {
    let t = Two { a: 3i64, b: 4i64 };
    let mut s = Total(0);
    t.feed(&mut s);
    p(s.0);
    t.feed_with(&mut s, true);
    p(s.0);
    let mut l = Last(0, 0);
    t.feed_with::<Last, i64>(&mut l, 99);
    p(l.0);
    p(l.1);
    nl();
    let n: Two<i64, i64> = Feed::make(true);
    p(n.a);
    p(n.b);
    let n = <Two<Two<i64, i64>, i64> as Feed>::make::<i64>(20);
    p(n.a.b);
    nl();
    let (x, y) = t.mix(true, b'c');
    p(x);
    p(y as i64);
    p(t.mix::<i64, ()>(7, ()).0);
    p(t.get(true, 0i64));
    p(t.get(false, 5i64));
    let c = t.chain(true).chain(false);
    p(c.a.num() * 10 + c.b.num());
    nl();
}
