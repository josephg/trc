// SPEC 11.3. Traits with type parameters: the impl is chosen by an argument, by the result, by a path or by a
// bound.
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

trait Conv<T> {
    fn conv(&self) -> T;
}
struct S(i64);
impl Conv<i64> for S {
    fn conv(&self) -> i64 {
        self.0
    }
}
impl Conv<bool> for S {
    fn conv(&self) -> bool {
        self.0 > 5
    }
}
impl<T: Conv<i64>> Conv<(T, i64)> for S
where
    S: Conv<T>,
{
    fn conv(&self) -> (T, i64) {
        let t: T = self.conv();
        let n = t.conv();
        (t, n)
    }
}
impl Conv<i64> for bool {
    fn conv(&self) -> i64 {
        *self as i64 + 70
    }
}
trait Add<R> {
    type Out;
    fn plus(self, r: R) -> Self::Out;
}
impl Add<i64> for i64 {
    type Out = i64;
    fn plus(self, r: i64) -> i64 {
        self + r
    }
}
impl Add<bool> for i64 {
    type Out = (i64, bool);
    fn plus(self, r: bool) -> (i64, bool) {
        (self, r)
    }
}
// The other way round: `From` and `Into`.
trait From1<T> {
    fn from1(t: T) -> Self;
}
impl From1<i64> for S {
    fn from1(t: i64) -> S {
        S(t)
    }
}
impl From1<bool> for S {
    fn from1(t: bool) -> S {
        S(if t { 11 } else { 22 })
    }
}
trait Into1<T> {
    fn into1(self) -> T;
}
impl<A, B: From1<A>> Into1<B> for A {
    fn into1(self) -> B {
        B::from1(self)
    }
}
// A parameter with a bound of its own, and two of them.
trait Fold<K: Conv<i64>, V> {
    fn fold(&self, k: K, v: V) -> V;
}
impl<V> Fold<bool, V> for S {
    fn fold(&self, k: bool, v: V) -> V {
        p(k.conv() + self.0);
        v
    }
}
fn two<T: Conv<i64> + Conv<bool>>(t: &T) -> i64 {
    let n: i64 = t.conv();
    if t.conv() { n } else { -n }
}
fn one<T>(t: &T) -> i64
where
    T: Conv<i64>,
{
    // One bound, so nothing else is needed.
    t.conv() * 2
}
fn add<A, B>(a: A, b: B) -> A::Out
where
    A: Add<B>,
{
    a.plus(b)
}
fn main() {
    let s = S(8);
    let n: i64 = s.conv();
    let b: bool = s.conv();
    p(n);
    p(b as i64);
    p(<S as Conv<i64>>::conv(&s));
    p(Conv::<bool>::conv(&s) as i64);
    let (x, y): (bool, i64) = s.conv();
    p(x as i64);
    p(y);
    nl();
    p(two(&s));
    p(two(&S(2)));
    p(one(&s));
    p(add(1i64, 2i64));
    let (c, d) = add(3i64, true);
    p(c);
    p(d as i64);
    p(4i64.plus(5i64));
    nl();
    let a: S = 5i64.into1();
    let b: S = true.into1();
    p(a.0);
    p(b.0);
    p(S::from1(false).0);
    p(s.fold(true, 4u8) as i64);
    nl();
}
