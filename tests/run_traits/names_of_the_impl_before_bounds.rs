// `Self::Scalar` in an impl is what the impl's own trait says, however many bounds on the same type have the name.
trait A {
    type Scalar;
    fn a(&self) -> Self::Scalar;
}
trait B {
    type Scalar;
}
struct Color<T>(T);
trait Mix {
    type Scalar;
    fn mix(self, by: Self::Scalar) -> Self;
}
impl<T: Copy + std::ops::Add<Output = T>> A for Color<T> {
    type Scalar = u8;
    fn a(&self) -> Self::Scalar {
        7
    }
}
impl<T> B for Color<T> {
    type Scalar = u16;
}
impl<T: Copy + std::ops::Add<Output = T>> Mix for Color<T>
where
    Self: A + B,
{
    type Scalar = T;
    fn mix(self, by: Self::Scalar) -> Self {
        let by: Self::Scalar = by;
        Color(self.0 + by)
    }
}
trait Named {
    type Scalar;
    fn of(x: Self::Scalar) -> Self::Scalar;
}
impl<T: A + B> Named for T {
    type Scalar = i64;
    fn of(x: Self::Scalar) -> Self::Scalar {
        let y: Self::Scalar = x + 1;
        y
    }
}
fn main() {
    assert_eq!(Color(1u32).mix(2).0, 3);
    assert_eq!((Color(1u8).a(), <Color<u8> as Named>::of(4)), (7, 5));
}
