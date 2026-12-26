// lifetime
type Two<'a, 'b, T> = (&'b T, &'a u8); type Bx<'a, T> = Box<dyn Fn(T) -> &'a u8 + 'a>; type Id<T> = T; type Df<'a, T = u8> = &'a T; struct W<'a>(&'a u8);
fn d() { let f: for<'a, 'b> fn(&'a u8, &'b u8) -> Id<&'b u8> = |x, y| x; f(&1, &2); } //~ ERROR
fn main() {}
