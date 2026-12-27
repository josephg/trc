// What is called has a signature that cannot be read: nothing is known of its parameters, not even `self`.
#![feature(generic_const_exprs)]
#![allow(incomplete_features)]
struct Row<const N: usize>;
impl<const N: usize> Row<N> {
    fn next(&self, by: u8) -> [u8; N + Missing::NUMBER] { //~ ERROR
        [by; 1]
    }
}
trait Shape<const N: usize> {
    fn sides(&self, by: u8) -> [u8; N + Missing::NUMBER]; //~ ERROR
}
fn all(shape: &dyn Shape<1>) {
    shape.sides(1);
}
fn main() {
    Row::<1>.next(1);
}
