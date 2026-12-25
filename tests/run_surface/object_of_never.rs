// `!` as an argument of the trait of an object, as in axum: `dyn ErasedIntoRoute<S, Infallible>`.
use std::convert::Infallible;
trait Into2<S, E> { fn copy(&self) -> Box<dyn Into2<S, E>>; fn go(self: Box<Self>, s: S) -> Result<u32, E>; }
struct Make<H>(H);
impl<S: 'static, H: Clone + Fn(S) -> u32 + 'static> Into2<S, Infallible> for Make<H> {
    fn copy(&self) -> Box<dyn Into2<S, Infallible>> { Box::new(Make(self.0.clone())) }
    fn go(self: Box<Self>, s: S) -> Result<u32, Infallible> { Ok((self.0)(s)) }
}
fn main() {
    let b: Box<dyn Into2<u8, Infallible>> = Box::new(Make(|x: u8| x as u32 + 1));
    println!("{:?} {:?}", b.copy().go(3), b.go(4));
}
