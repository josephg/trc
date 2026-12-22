// Fn traits as supertraits, in blanket impls, where clauses, struct bounds and with projections.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        num((n as u64).wrapping_neg());
    } else {
        num(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
trait Func<A> {
    type Out;
    fn call_it(&self, a: A) -> Self::Out;
}
impl<A, R, F: Fn(A) -> R> Func<A> for F {
    type Out = R;
    fn call_it(&self, a: A) -> R {
        self(a)
    }
}
fn via<A, F: Func<A>>(f: &F, a: A) -> F::Out {
    f.call_it(a)
}
fn map2<T, U, F>(a: T, b: T, f: F) -> (U, U)
where
    for<'a> F: Fn(&'a T) -> U,
{
    (f(&a), f(&b))
}
fn hr<F: for<'a> Fn(&'a [i64]) -> &'a i64>(f: F) -> i64 {
    let v = [4, 5, 6];
    *f(&v)
}
struct Lazy<T, F: Fn() -> T> {
    f: F,
    n: i64,
}
impl<T, F: Fn() -> T> Lazy<T, F> {
    fn get(&mut self) -> T {
        self.n += 1;
        (self.f)()
    }
}
trait Visit {
    fn visit<F: FnMut(i64)>(&self, f: &mut F);
}
struct Leaf(i64);
struct Node<L, R>(L, R);
impl Visit for Leaf {
    fn visit<F: FnMut(i64)>(&self, f: &mut F) {
        f(self.0)
    }
}
impl<L: Visit, R: Visit> Visit for Node<L, R> {
    fn visit<F: FnMut(i64)>(&self, f: &mut F) {
        self.0.visit(f);
        self.1.visit(&mut |x| f(x * 10));
    }
}
trait Iter: Sized {
    type Item;
    fn next(&mut self) -> Opt<Self::Item>;
    fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Map<Self, F> {
        Map { it: self, f }
    }
    fn filter<P: FnMut(&Self::Item) -> bool>(self, p: P) -> Filter<Self, P> {
        Filter { it: self, p }
    }
    fn fold<B, F: FnMut(B, Self::Item) -> B>(mut self, init: B, mut f: F) -> B {
        let mut acc = init;
        while let Opt::Some(x) = self.next() {
            acc = f(acc, x);
        }
        acc
    }
    fn for_each<F: FnMut(Self::Item)>(self, mut f: F) {
        self.fold((), |_, x| f(x))
    }
    fn sum(self) -> i64
    where
        Self::Item: Into64,
    {
        self.fold(0, |a, x| a + x.into64())
    }
}
trait Into64 {
    fn into64(self) -> i64;
}
impl Into64 for i64 {
    fn into64(self) -> i64 {
        self
    }
}
impl Into64 for u8 {
    fn into64(self) -> i64 {
        self as i64
    }
}
enum Opt<T> {
    None,
    Some(T),
}
struct Range(i64, i64);
impl Iter for Range {
    type Item = i64;
    fn next(&mut self) -> Opt<i64> {
        if self.0 < self.1 {
            self.0 += 1;
            Opt::Some(self.0 - 1)
        } else {
            Opt::None
        }
    }
}
struct Map<I, F> {
    it: I,
    f: F,
}
impl<B, I: Iter, F: FnMut(I::Item) -> B> Iter for Map<I, F> {
    type Item = B;
    fn next(&mut self) -> Opt<B> {
        match self.it.next() {
            Opt::Some(x) => Opt::Some((self.f)(x)),
            Opt::None => Opt::None,
        }
    }
}
struct Filter<I, P> {
    it: I,
    p: P,
}
impl<I: Iter, P: FnMut(&I::Item) -> bool> Iter for Filter<I, P> {
    type Item = I::Item;
    fn next(&mut self) -> Opt<I::Item> {
        loop {
            match self.it.next() {
                Opt::Some(x) => {
                    if (self.p)(&x) {
                        return Opt::Some(x);
                    }
                }
                Opt::None => return Opt::None,
            }
        }
    }
}
fn main() {
    p(via(&|x: i64| x + 1, 5));
    p(via(&|(a, b): (i64, i64)| a * b, (5, 6)));
    let t = map2(3i64, 4, |x| *x * 2);
    p(t.0 + t.1);
    p(hr(|s| &s[1]));
    let k = 9;
    let mut l = Lazy { f: || k * 2, n: 0 };
    p(l.get() + l.get() + l.n);
    nl();
    let t = Node(Node(Leaf(1), Leaf(2)), Node(Leaf(3), Node(Leaf(4), Leaf(5))));
    let mut s = 0;
    t.visit(&mut |x| {
        p(x);
        s += x;
    });
    p(s);
    nl();
    let m = 3;
    p(Range(0, 10).map(|x| x * m).filter(|x| *x % 2 == 0).sum());
    p(Range(0, 10).filter(|&x| x > m).map(|x| x as u8).sum());
    p(Range(1, 6).fold(1, |a, b| a * b));
    let mut n = 0;
    Range(0, 4).map(|x| (x, x * x)).for_each(|(a, b)| n += a * 100 + b);
    p(n);
    p(Range(0, 3).map(|x| Range(0, x).map(move |y| x * y).sum()).sum());
    nl();
}
