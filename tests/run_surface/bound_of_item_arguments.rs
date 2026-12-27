// `Item<X> = Y` in a bound, where `X` is what the associated type asks for: by itself, by a bound of the fn, or by the trait around.
trait M { type U<A: Copy>; type P<A> where A: Clone; fn u<A: Copy>(&self, a: A) -> Self::U<A>; }
struct Pair;
impl M for Pair { type U<A: Copy> = [A; 2]; type P<A> = A where A: Clone; fn u<A: Copy>(&self, a: A) -> [A; 2] { [a, a] } }
fn known(x: impl M<U<u8> = [u8; 2]>) -> usize { x.u(3u8).len() }
fn parameter<X: M<U<A> = [A; 2]>, A: Copy + Into<u32>>(x: X, a: A) -> u32 { x.u(a).map(Into::into).iter().sum() }
fn behind<X, A>(x: X, a: A) -> A where X: M<P<A> = A, U<A> = [A; 2]>, A: Copy { x.u(a)[1] }
struct S<X: M<U<A> = [A; 2]>, A: Copy>(X, A);
impl<X: M<U<A> = [A; 2]>, A: Copy + std::fmt::Debug> S<X, A> { fn show(&self) -> String { format!("{:?}", self.0.u(self.1)) } }
trait Sub<A: Copy>: M<U<A> = [A; 2]> { fn first(&self, a: A) -> A { self.u(a)[0] } }
impl<A: Copy> Sub<A> for Pair {}
fn main() {
    println!("{} {} {}", known(Pair), parameter(Pair, 7u8), behind(Pair, 'x'));
    println!("{} {}", S(Pair, 1.5).show(), Pair.first(9));
}
