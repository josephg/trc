// E0309
trait Dp<'a, A>: Sized where A: 'a { type F: Clone; } enum Dc<'a, D, A> where D: Dp<'a, A> { Text(&'a str), Ann(A, D), Fun(D::F) } struct Bd<'a, A>(Box<Dc<'a, Bd<'a, A>, A>>); impl<'a, A> Dp<'a, A> for Bd<'a, A> { type F = u8; } struct No<'a, A>(&'a str, A); trait Dr {} impl<A> Dr for A {} struct S2<'a, D, A>(D::F, &'a A) where D: Dp<'a, A>;
fn c<'a, 'b, A>(d: Bd<'a, A>, y: &'b u8, x: A) -> Box<dyn Dr + 'b> { Box::new(x) } //~ ERROR
fn main() {}
