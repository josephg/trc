type Two<'a, 'b, T> = (&'b T, &'a u8); type Bx<'a, T> = Box<dyn Fn(T) -> &'a u8 + 'a>; type Id<T> = T; type Df<'a, T = u8> = &'a T; struct W<'a>(&'a u8);
fn a() { let f: for<'a, 'b> fn(&'a u8, &'b u8) -> Two<'a, 'b, u8> = |x, y| (y, x); f(&1, &2); }
fn c() { let f: for<'a, 'b> fn(&'a u8, &'b u8) -> Id<&'b u8> = |x, y| y; f(&1, &2); }
fn e() { let f: for<'a, 'b> fn(&'a u8, &'b u8) -> Df<'b> = |x, y| y; f(&1, &2); }
fn f(x: for<'a, 'b> fn(&'a u8, &'b u8) -> Id<&'b u8>) -> u8 { let a = 1; let r = { let b = 2; x(&b, &a) }; *r }
fn h(x: &dyn for<'a, 'b> Fn(&'a u8, Id<W<'b>>) -> Option<Id<W<'b>>>) -> u8 { let a = 1; let r = { let b = 2; x(&b, W(&a)) }; *r.unwrap().0 }
fn j() { trait D { type V<'a>; } struct K; impl D for K { type V<'a> = String; } type C<'a, X, T = <X as D>::V<'a>> = (&'a X, T); type R<X> = for<'a> fn(C<'a, X>) -> &'a X; let f: R<K> = |x| x.0; f((&K, String::new())); }
fn k() { trait D { type V<'a>; } struct K; impl D for K { type V<'a> = &'a u8; } type C<'a, X, T = <X as D>::V<'a>> = (&'a X, T); type R<X> = for<'a, 'b> fn(C<'a, X>, C<'b, X>) -> C<'b, X>; let f: R<K> = |x, y| y; f((&K, &1), (&K, &2)); }
fn main() {}
