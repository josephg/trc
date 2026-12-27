// A closure waits until all other arguments have told their types: also with an attribute in front of it, or of the
// others, and where a `cfg` leaves one out.
fn steps<T, R>(all: &[T], n: usize, first: impl FnOnce(&[T], usize) -> R, next: impl Fn(usize, usize, &mut R), last: impl Fn(&R)) {
    let mut r = first(all, n);
    next(0, 1, &mut r);
    last(&r);
}
fn two<A>(a: impl Fn(u8) -> A, b: impl Fn(u8, A) -> u8, c: u8) -> u8 { b(c, a(c)) }
struct S;
impl S {
    fn both<A: Copy>(&self, a: A, f: impl Fn(A) -> A, #[allow(unused)] g: impl Fn(A, A) -> bool) -> bool { g(f(a), a) }
}
fn main() {
    let all = [1u8, 2, 3];
    let mut out = vec![];
    steps(
        &all,
        2,
        #[inline(always)]
        |all, n| {
            (0..n).for_each(|i| out.push(all[i]));
            out
        },
        #[inline(always)]
        |i, j, r| {
            r[i] = all[j + 1];
        },
        #[allow(unused)]
        |r| println!("{r:?}"),
    );
    println!("{}", two(#[inline] |d| d as u16 + 1, #[inline] |i, r| i + r as u8, #[allow(unused)] 3));
    println!("{}", two(|d| d, #[cfg(any())] |a, b, c| a, #[cfg(all())] |i, r| i * r, #[cfg(any())] 4, 5));
    println!("{}", S.both(#[allow(unused)] 1, #[inline] |x| x + 1, #[inline] |x, y| x > y));
}
