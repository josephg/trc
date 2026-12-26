// lifetime
trait Dp<'a, A>: Sized where A: 'a { type F: Clone; } enum Dc<'a, D, A> where D: Dp<'a, A> { Text(&'a str), Ann(A, D), Fun(D::F) } struct Bd<'a, A>(Box<Dc<'a, Bd<'a, A>, A>>); impl<'a, A> Dp<'a, A> for Bd<'a, A> { type F = u8; } struct No<'a, A>(&'a str, A); trait Dr {} impl<A> Dr for A {} struct S2<'a, D, A>(D::F, &'a A) where D: Dp<'a, A>;
fn e<'a, 'b>(d: No<'a, &'b u8>, x: &'b u8) -> &'a u8 { x } //~ ERROR
fn main() {}
