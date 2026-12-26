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
fn a<'a>(i: &'a [u8]) -> &'a [u8] { m3(tu("a"), i) }
fn b<'a>(i: &'a [u8]) -> &'a [u8] { m3(t2("a"), i) }
fn c<'a>(i: &'a [u8]) -> &'a [u8] { m3(t4, i) }
fn d<'a>(i: &'a [u8]) -> &'a [u8] { m3(|i| t4(i), i) }
fn e<'a>(i: &'a [u8]) { m2(tu("a"), id); }
fn f<'a>(i: &'a [u8]) { m2(t2::<&'a [u8]>("a"), std::str::from_utf8); }
fn g<'a>(i: &'a [u8]) { mr(t2::<&'a [u8]>("a"), id); }
fn h<'a>(i: &'a [u8]) { m2(|i: &'a [u8]| t4(i), |x: &'a [u8]| id(x)); }
fn i<'a>(i: &'a [u8]) -> Result<(&'a [u8], &'a str), u8> { m2(t2("a"), id).parse(i) }
fn j<'a>(i: &'a [u8]) -> Result<(&'a [u8], &'a str), u8> { mr(t2("a"), id).parse(i) }
fn q<'a>(i: &'a [u8]) -> &'a [u8] { let f: fn(&'a [u8]) -> Result<(&'a [u8], &'a [u8]), u8> = t4; m3(f, i) }
fn main() {}
