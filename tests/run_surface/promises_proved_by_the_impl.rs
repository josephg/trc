// A bound of the impl implies the trait that it is of, and something else says what the associated types have.
use std::ops::Add;
trait Encoder { type Size: Add<Output = Self::Size> + Copy; }
trait Sub: Encoder { type Actual: Add<Output = Self::Actual> + Copy; }
impl<T: Sub> Encoder for T { type Size = <T as Sub>::Actual; }
struct U;
impl Sub for U { type Actual = u16; }
trait Named { type Name: AsRef<str>; }
trait Thing: Named { type Text; }
impl<T: Thing> Named for T where T::Text: AsRef<str> { type Name = T::Text; }
struct V;
impl Thing for V { type Text = String; }
trait Lists { type Of<X: Clone>: IntoIterator<Item = X>; }
trait Vecs: Lists {}
impl<T: Vecs> Lists for T { type Of<X: Clone> = Vec<X>; }
impl Vecs for U {}
struct W<T>(T);
impl<T: Sub> Encoder for W<T> { type Size = <T as Encoder>::Size; }
fn twice<T: Encoder>(x: T::Size) -> T::Size { x + x }
fn long<T: Named>(x: T::Name) -> usize { x.as_ref().len() }
fn sum<T: Lists>(x: T::Of<i32>) -> i32 { x.into_iter().sum() }
fn main() {
    println!("{} {} {} {}", twice::<U>(21), twice::<W<U>>(4), long::<V>("abc".into()), sum::<U>(vec![1, 2]));
}
