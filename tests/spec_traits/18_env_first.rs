// SPEC 11.3. A where-clause is used before an impl, and keeps associated types opaque.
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

trait Tr {
    type Out;
    fn out(&self) -> Self::Out;
    fn name() -> i64;
}
impl Tr for i64 {
    type Out = i64;
    fn out(&self) -> i64 {
        *self
    }
    fn name() -> i64 {
        1
    }
}
impl<T: Tr> Tr for (T, T) {
    type Out = (T::Out, T::Out);
    fn out(&self) -> Self::Out {
        (self.0.out(), self.1.out())
    }
    fn name() -> i64 {
        T::name() * 10 + 2
    }
}
trait Conv<T> {
    fn conv(&self) -> T;
}
impl Conv<i64> for i64 {
    fn conv(&self) -> i64 {
        *self + 1
    }
}
impl Conv<bool> for i64 {
    fn conv(&self) -> bool {
        true
    }
}
// `T::Out` is no known type here, but the same type everywhere.
fn hold<T: Tr>(t: &T, mut old: T::Out) -> (T::Out, T::Out) {
    let new = t.out();
    let first = old;
    old = new;
    (first, old)
}
// The impl for pairs applies to `(T, T)`, with the bound used for its parts.
fn pair<T: Tr>(a: T, b: T) -> (T::Out, T::Out) {
    p(<(T, T) as Tr>::name());
    (a, b).out()
}
// Two bounds of one trait: the result decides.
fn both<T: Conv<i64> + Conv<bool>>(t: T) -> i64 {
    if t.conv() { t.conv() } else { 0 }
}
fn nested<T>(t: &T) -> i64
where
    T: Tr,
    T::Out: Tr,
    <T::Out as Tr>::Out: Conv<i64>,
{
    t.out().out().conv() * 2
}
fn main() {
    let (a, b) = hold(&3i64, 4);
    p(a);
    p(b);
    let ((a, b), (c, d)) = pair((1i64, 2i64), (3, 4));
    p(a * 1000 + b * 100 + c * 10 + d);
    p(both(6i64));
    p(nested(&8i64));
    nl();
}
