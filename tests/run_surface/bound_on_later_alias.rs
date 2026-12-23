// Bounds in an impl header on an associated type that only an impl further down gives, under the name of an alias.
trait U {} trait NZ {} trait Gcd<R> { type Output; } type Gcf<A, B> = <A as Gcd<B>>::Output;
struct P<T>(T); struct N<T>(T); struct Z; struct T1<U>(U);
impl U for Z {} impl<T> U for T1<T> {} impl<T> NZ for T1<T> {}
impl<A> Gcd<T1<A>> for T1<Z> { type Output = T1<Z>; }
impl<U1, U2> Gcd<P<U2>> for P<U1> where U1: U + NZ + Gcd<U2>, U2: U + NZ, Gcf<U1, U2>: U + NZ { type Output = P<Gcf<U1, U2>>; }
impl<U1, U2> Gcd<N<U2>> for P<U1> where U1: U + NZ + Gcd<U2>, U2: U + NZ, Gcf<U1, U2>: U + NZ { type Output = P<Gcf<U1, U2>>; }
fn main() { println!("{}", std::any::type_name::<Gcf<P<T1<Z>>, N<T1<u8>>>>()); }
