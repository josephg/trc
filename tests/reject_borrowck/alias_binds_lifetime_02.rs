// E0597
type Two<'a, 'b, T> = (&'b T, &'a u8); type Bx<'a, T> = Box<dyn Fn(T) -> &'a u8 + 'a>; type Id<T> = T; type Df<'a, T = u8> = &'a T; struct W<'a>(&'a u8);
fn g(x: for<'a, 'b> fn(&'a u8, &'b u8) -> Id<&'a u8>) -> u8 { let a = 1; let r = { let b = 2; x(&b, &a) }; *r } //~ ERROR
fn main() {}
