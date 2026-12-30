trait Parser: Sized { type Output; fn parse(self) -> Result<Self::Output, String>; }
impl<F, T> Parser for F where F: FnOnce(&u8) -> Result<T, String> {
    type Output = T;
    fn parse(self) -> Result<Self::Output, String> { let node = self(&1)?; Ok(node) }
}
trait P2: Sized { type Output; fn parse(self) -> Self::Output; } trait Get<A> { type O; fn get(self) -> Self::O; }
impl<F, T> P2 for F where F: Get<u8, O = T> { type Output = T; fn parse(self) -> Self::Output { self.get() } }
impl Get<u8> for i32 { type O = String; fn get(self) -> String { "x".into() } }
trait Try { type Output; }
struct W(u8);
impl Try for W { type Output = u8; }
// `T: Try` stands behind the bounds that need it.
fn both<R, ID, T>(i: ID, r: R) -> T where R: Fn(T::Output, T::Output) -> T, ID: Fn() -> T::Output, T: Try { r(i(), i()) }
fn main() {
    println!("{:?} {} {}", (|x: &u8| Ok(*x + 1)).parse(), P2::parse(3), both(|| 3, |a, b| W(a + b)).0);
}
