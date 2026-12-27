// `&a.into() - &b`: what the left operand is follows from the right one, if one impl takes that.
use std::ops::{Add, BitXor, Mul, Sub};
#[derive(Debug, Clone, PartialEq)]
struct Dense<F>(Vec<F>);
#[derive(Clone)]
struct Sparse<F>(F, usize);
enum Either<'a, F> { Lent(&'a Dense<F>), Few(Sparse<F>) }
impl<'a, F> Clone for Either<'a, F> where F: Copy {
    fn clone(&self) -> Self { match self { Either::Lent(d) => Either::Lent(d), Either::Few(s) => Either::Few(s.clone()) } }
}
impl<'a, F: Copy + Default> From<Either<'a, F>> for Dense<F> {
    fn from(e: Either<'a, F>) -> Self {
        match e { Either::Lent(d) => Dense(d.0.clone()), Either::Few(Sparse(x, n)) => Dense((0..n).map(|i| if i + 1 == n { x } else { F::default() }).collect()) }
    }
}
impl<'a, F: Copy + Sub<Output = F>> Sub<&'a Dense<F>> for &Dense<F> {
    type Output = Dense<F>;
    fn sub(self, o: &'a Dense<F>) -> Dense<F> { Dense(self.0.iter().zip(&o.0).map(|(a, b)| *a - *b).collect()) }
}
impl<'a, F: Copy + Mul<Output = F>> Mul<&'a Dense<F>> for &Dense<F> {
    type Output = Dense<F>;
    fn mul(self, o: &'a Dense<F>) -> Dense<F> { Dense(self.0.iter().zip(&o.0).map(|(a, b)| *a * *b).collect()) }
}
impl<F: Copy + Mul<Output = F>> Mul<F> for &Dense<F> {
    type Output = Dense<F>;
    fn mul(self, o: F) -> Dense<F> { Dense(self.0.iter().map(|a| *a * o).collect()) }
}
fn rest<F: Copy + Default + Sub<Output = F> + Mul<Output = F>>(a: &Either<F>, q: Dense<F>, by: &Either<F>) -> (Dense<F>, Dense<F>) {
    let r = &a.clone().into() - &(&q * &by.clone().into());
    (q, r)
}
fn last(a: &Either<i32>, b: &Dense<i32>) -> Dense<i32> { &a.clone().into() - b }
// Numbers have many impls: there it is one because of what comes later.
fn numbers() -> (i32, u64, f32) {
    let f = |a| &a + 1;
    let v: Vec<u64> = vec![1, 2, 3];
    let s = v.iter().fold(0, |a, b| &a + b);
    let mut m = Default::default();
    let n = &m * 2.5;
    m = 3f32;
    (f(2), s, n + m)
}
#[derive(Clone, Copy, Debug)]
struct Bits(u8);
impl BitXor<Bits> for &Bits { type Output = Bits; fn bitxor(self, o: Bits) -> Bits { Bits(self.0 ^ o.0) } }
impl From<u8> for Bits { fn from(x: u8) -> Bits { Bits(x) } }
impl Add<&str> for &Bits { type Output = String; fn add(self, o: &str) -> String { format!("{}{o}", self.0) } }
fn sum<T: Default + Copy>(v: &[T]) -> T where for<'a> &'a T: Add<&'a T, Output = T> {
    let mut s = Default::default();
    for x in v { s = &s + x; }
    s
}
fn main() {
    println!("{}", sum(&[1, 2, 3]));
    let (a, b) = (Dense(vec![9, 8, 7]), Either::Few(Sparse(2, 3)));
    println!("{:?} {:?}", rest(&Either::Lent(&a), Dense(vec![1, 2, 3]), &b), last(&b, &a));
    println!("{:?} {:?} {}", numbers(), &5.into() ^ Bits(3), &Bits::from(1) + "x");
}
