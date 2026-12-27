// What the types of an impl must be follows from the bounds of the trait below, or from those of another type.
trait Super {
    type S: Copy;
    fn number(&self) -> u8;
}
trait Sub: Super {
    type A: Copy;
    fn value(&self) -> Self::A;
}
impl<T: Sub> Super for T {
    type S = T::A;
    fn number(&self) -> u8 {
        let (a, _b) = (self.value(), self.value());
        std::mem::size_of_val(&(a, a)) as u8
    }
}
struct Of<T>(T);
impl<T: Super> Super for Of<T> {
    type S = T::S;
    fn number(&self) -> u8 {
        self.0.number() + std::mem::size_of::<T::S>() as u8
    }
}
struct Five;
impl Sub for Five {
    type A = u8;
    fn value(&self) -> u8 {
        5
    }
}
fn main() {
    println!("{}", Of(Of(Five)).number());
}
