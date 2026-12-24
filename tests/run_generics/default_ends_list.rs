// The `>` of a default and that of the list in one token with the `=` behind them.
type A<T = Vec<Vec<u8>>>= T;
type B<T = Vec<u8>>= T;
type C<T = u8>= (T, T);
type D<T, U = Option<Option<Option<u8>>>>= (T, U);
trait Tr<X> {}
impl Tr<u8> for u16 {}
struct S<T: Tr<u8>= u16>(T);
struct R<const N: usize= 3, T: Tr<u8> = u16>([T; N]);

fn main() {
    let a: A = vec![vec![1]];
    let b: B = vec![2, 3];
    let c: C = (4, 5);
    let d: D<u8> = (6, Some(Some(None)));
    let s: S = S(7);
    let r: R = R([8, 9, 10]);
    println!("{a:?} {b:?} {c:?} {d:?} {} {:?}", s.0, r.0);
}
