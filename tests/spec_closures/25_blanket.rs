// SPEC 11.4 with 11.3. Traits for everything that is Fn, selection by it, and projections in Fn bounds.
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

trait Op {
    fn op(&self, x: i64) -> i64;
    fn then<G: Op>(self, g: G) -> Then<Self, G>
    where
        Self: Sized,
    {
        Then { f: self, g }
    }
}
impl<F: Fn(i64) -> i64> Op for F {
    fn op(&self, x: i64) -> i64 {
        self(x)
    }
}
struct Then<F, G> {
    f: F,
    g: G,
}
impl<F: Op, G: Op> Op for Then<F, G> {
    fn op(&self, x: i64) -> i64 {
        self.g.op(self.f.op(x))
    }
}
trait Coll {
    type Item;
    fn at(&self, i: usize) -> Self::Item;
    fn size(&self) -> usize;
    fn each<F: FnMut(Self::Item)>(&self, mut f: F) {
        for i in 0..self.size() {
            f(self.at(i));
        }
    }
    fn fold<A, F: Fn(A, Self::Item) -> A>(&self, a: A, f: F) -> A {
        let mut a = a;
        for i in 0..self.size() {
            a = f(a, self.at(i));
        }
        a
    }
}
struct Up(usize);
impl Coll for Up {
    type Item = i64;
    fn at(&self, i: usize) -> i64 {
        i as i64
    }
    fn size(&self) -> usize {
        self.0
    }
}
// A collection made by a closure.
struct Gen<F> {
    n: usize,
    f: F,
}
impl<R, F: Fn(usize) -> R> Coll for Gen<F> {
    type Item = R;
    fn at(&self, i: usize) -> R {
        (self.f)(i)
    }
    fn size(&self) -> usize {
        self.n
    }
}
fn use_op<O: Op>(o: O) -> i64 {
    o.op(1) + o.op(2)
}
fn key<C: Coll, K, F>(c: &C, f: F, g: fn(K) -> i64) -> i64
where
    F: Fn(C::Item) -> K,
{
    let mut t = 0;
    c.each(|x| t += g(f(x)));
    t
}
fn dbl(x: i64) -> i64 {
    x * 2
}
fn main() {
    let k = 5;
    let add = |x: i64| x + k;
    p(add.op(1));
    p(use_op(add));
    p(use_op(dbl));
    p(use_op(add.then(dbl)));
    p(use_op(add.then(dbl).then(|x: i64| x - 1)));
    p((dbl as fn(i64) -> i64).op(9));
    nl();
    let c = Up(5);
    p(c.fold(0, |a, x| a * 10 + x));
    p(c.fold((0, 1), |a: (i64, i64), x| (a.0 + x, a.1 * (x + 1))).1);
    let mut last = 0;
    c.each(|x| last = x);
    p(last);
    p(key(&c, |x| (x, x > 2), |t| if t.1 { t.0 } else { 100 }));
    p(key(&c, dbl, |n| n));
    let g = Gen {
        n: 4,
        f: |i| i as i64 * k,
    };
    p(g.fold(0, |a, x| a + x));
    p(key(&g, |x| x as u8, |b| b as i64 + 1));
    nl();
}
