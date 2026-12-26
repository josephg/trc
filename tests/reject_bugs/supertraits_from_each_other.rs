// The impls of `Part` and `Whole` take `Copy` from each other: one has it from the bound of the associated type, the other asks for it.
trait Part<X>: Copy {}
trait Whole: Sized {
    type It: Part<Self>;
}
impl<T: Whole> Part<T> for T::It {}
impl Whole for String {
    type It = String; //~ ERROR
}
fn main() {}
