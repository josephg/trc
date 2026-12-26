// lifetime
type Two<'a, 'b, T> = (&'b T, &'a u8); type Bx<'a, T> = Box<dyn Fn(T) -> &'a u8 + 'a>; type Id<T> = T; type Df<'a, T = u8> = &'a T; struct W<'a>(&'a u8);
fn l() { trait D { type V<'a>; } struct K; impl D for K { type V<'a> = &'a u8; } type C<'a, X, T = <X as D>::V<'a>> = (&'a X, T); type R<X> = for<'a, 'b> fn(C<'a, X>, C<'b, X>) -> C<'b, X>; let f: R<K> = |x, y| x; f((&K, &1), (&K, &2)); } //~ ERROR
fn main() {}
