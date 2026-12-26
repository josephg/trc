// lifetime
trait Pr<I> { type Output; type Error; fn parse(&mut self, i: I) -> Result<(I, Self::Output), Self::Error>; }
impl<I, O, E, F: FnMut(I) -> Result<(I, O), E>> Pr<I> for F { type Output = O; type Error = E; fn parse(&mut self, i: I) -> Result<(I, O), E> { self(i) } }
struct Mr<F, G>(F, G); impl<I: Clone, F: Pr<I>, G: FnMut(<F as Pr<I>>::Output) -> Result<O2, E2>, O2, E2> Pr<I> for Mr<F, G> { type Output = O2; type Error = F::Error; fn parse(&mut self, i: I) -> Result<(I, O2), F::Error> { let (i, o) = self.0.parse(i)?; match (self.1)(o) { Ok(x) => Ok((i, x)), _ => loop {} } } }
pub fn mr<I: Clone, O2, E2, F: Pr<I>, G: FnMut(<F as Pr<I>>::Output) -> Result<O2, E2>>(f: F, g: G) -> impl Pr<I, Output = O2, Error = <F as Pr<I>>::Error> { Mr(f, g) }
pub fn m2<I: Clone, O2, E2, F: Pr<I>, G: FnMut(<F as Pr<I>>::Output) -> Result<O2, E2>>(f: F, g: G) -> Mr<F, G> { Mr(f, g) }
pub fn m3<I: Clone, F: Pr<I>>(f: F, i: I) -> F::Output { loop {} }
pub fn tu<'a>(t: &'static str) -> impl Fn(&'a [u8]) -> Result<(&'a [u8], &'a [u8]), u8> { move |i| Ok((i, i)) }
pub fn t2<I: Copy>(t: &'static str) -> impl Fn(I) -> Result<(I, I), u8> { move |i| Ok((i, i)) }
pub fn t4(i: &[u8]) -> Result<(&[u8], &[u8]), u8> { Ok((i, i)) }
pub fn id<'a>(x: &'a [u8]) -> Result<&'a str, u8> { loop {} }
fn p<'a>(i: &'a [u8]) -> &'static [u8] { let f: fn(&'static [u8]) -> Result<(&'static [u8], &'static [u8]), u8> = t4; m3(f, i) } //~ ERROR
fn main() {}
