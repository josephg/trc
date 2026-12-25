// The impl chosen for `Map<impl Iterator, F>` in a generic fn: the first is known when lifetimes are looked at, `F` stays a parameter.
// A panic of the compiler there is caught; `DERUST_STRICT` shows it.
fn odd<'a>(l: &'a [u32]) -> impl Iterator<Item = &'a u32> + 'a { l.iter().filter(|x| **x % 2 == 1) }
fn first<T, U, F: FnMut(&u32) -> U>(l: &[u32], t: T, f: F) -> Option<(T, U)> {
    let mut i = odd(l).map(f);
    let u = i.next();
    u.map(|u| (t, u))
}
fn all<A, B: Copy, R: Into<u64>, F: Fn(&u32) -> R>(l: &[u32], _: A, b: B, f: F) -> (u64, B) {
    let it = odd(l).map(|x| f(x)).zip(std::iter::repeat(b));
    let mut n = 0;
    for (x, _) in it { n += x.into(); }
    (n, b)
}
fn main() {
    assert_eq!(first(&[2, 3, 4], "t", |x| x + 1), Some(("t", 4)));
    assert_eq!(all(&[1, 2, 3], (), 'b', |x| *x), (4, 'b'));
}
