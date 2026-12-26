// More than 64 bounds follow from one: they are kept for the next fn that begins with the same (faer). What a fn, an impl
// or a trait says besides must not get lost, nor come into another scope.
use std::fmt::Debug;

macro_rules! chain {
    ($first:ident) => { pub trait $first { type Real: Debug + Copy; fn real(&self) -> Self::Real; } };
    ($first:ident $second:ident $($rest:ident)*) => {
        pub trait $first: $second { fn $first(&self) -> &'static str { stringify!($first) } }
        chain!($second $($rest)*);
    };
}
#[allow(non_snake_case, unused)]
mod long {
    use super::*;
    chain!(A00 A01 A02 A03 A04 A05 A06 A07 A08 A09 A10 A11 A12 A13 A14 A15 A16 A17 A18 A19 A20 A21 A22 A23 A24 A25 A26 A27
        A28 A29 A30 A31 A32 A33 A34 A35 A36 A37 A38 A39 A40 A41 A42 A43 A44 A45 A46 A47 A48 A49 A50 A51 A52 A53 A54 A55
        A56 A57 A58 A59 A60 A61 A62 A63 A64 A65 A66 A67 A68 A69 End);
    macro_rules! all {
        ($t:ty: $($name:ident)*) => { $(impl $name for $t {})* };
    }
    impl End for f32 { type Real = f32; fn real(&self) -> f32 { *self } }
    impl End for u8 { type Real = i64; fn real(&self) -> i64 { *self as i64 - 300 } }
    macro_rules! both {
        ($($name:ident)*) => { all!(f32: $($name)*); all!(u8: $($name)*); };
    }
    both!(A00 A01 A02 A03 A04 A05 A06 A07 A08 A09 A10 A11 A12 A13 A14 A15 A16 A17 A18 A19 A20 A21 A22 A23 A24 A25 A26 A27
        A28 A29 A30 A31 A32 A33 A34 A35 A36 A37 A38 A39 A40 A41 A42 A43 A44 A45 A46 A47 A48 A49 A50 A51 A52 A53 A54 A55
        A56 A57 A58 A59 A60 A61 A62 A63 A64 A65 A66 A67 A68 A69);
}
use long::*;

fn plain<T: A00>(x: T) -> T::Real { x.real() }
fn again<T: A00>(x: &T) -> (&'static str, T::Real) { (x.A33(), x.real()) }
fn told<T: A00<Real = i64>>(x: T) -> i64 { x.real() + 1 }
fn told_again<T: A00<Real = f32>>(x: T) -> f32 { x.real() * 2.0 }
fn two<T: A00, U: A00<Real = T::Real>>(x: T, y: U) -> [T::Real; 2] { [x.real(), y.real()] }
fn other_place<U, T: A00>(x: T, _: U) -> T::Real { x.real() }

struct Row<T>(Vec<T>);
impl<T: A00> Row<T> {
    fn first(&self) -> T::Real { self.0[0].real() }
    fn sum(&self) -> T::Real where T::Real: std::iter::Sum { self.0.iter().map(|x| x.real()).sum() }
}
trait Show { fn show(&self) -> String; fn twice(&self) -> String { self.show() + &self.show() } }
impl<T: A00> Show for Row<T> { fn show(&self) -> String { format!("{:?}", self.first()) } }
impl<T: A00<Real = i64>> Row<T> { fn wide(&self) -> i64 { self.first() - 1 } }

trait Own: A00 {
    fn own(&self) -> Self::Real { self.real() }
    fn with<U: A00<Real = Self::Real>>(&self, u: U) -> (Self::Real, Self::Real) { (self.own(), u.real()) }
}
impl Own for f32 {}

fn main() {
    println!("{:?} {:?} {:?}", plain(1.5f32), plain(7u8), again(&2.5f32));
    println!("{} {} {:?} {:?}", told(1u8), told_again(1.25f32), two(1f32, 2f32), other_place(3u8, ""));
    let row = Row(vec![1u8, 2]);
    println!("{:?} {} {} {}", row.first(), row.sum(), row.twice(), row.wide());
    println!("{:?} {:?}", 4f32.own(), 4f32.with(5f32));
}
