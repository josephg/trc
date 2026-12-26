// E0597
type Two<'a, 'b, T> = (&'b T, &'a u8); type Bx<'a, T> = Box<dyn Fn(T) -> &'a u8 + 'a>; type Id<T> = T; type Df<'a, T = u8> = &'a T; struct W<'a>(&'a u8);
fn i(x: &dyn for<'a, 'b> Fn(&'a u8, Id<W<'b>>) -> Option<Id<W<'a>>>) -> u8 { let a = 1; let r = { let b = 2; x(&b, W(&a)) }; *r.unwrap().0 } //~ ERROR
fn main() {}
