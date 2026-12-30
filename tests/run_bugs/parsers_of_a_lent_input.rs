use std::marker::PhantomData; type Res<O, E> = Result<O, E>;
trait Stream {} #[derive(Debug, Clone)] struct Lo<T>(T); impl<'a> Stream for Lo<&'a str> {} struct St<I, S>(I, S); impl<I: Stream, S> Stream for St<I, S> {} type Input<'b> = St<Lo<&'b str>, u8>;
trait Parser<I, O, E> { fn pn(&mut self, i: &mut I) -> Res<O, E>; fn map<G, O2>(self, g: G) -> Map<Self, G, I, O, O2, E> where G: FnMut(O) -> O2, Self: Sized { Map(self, g, PhantomData) } fn byr(&mut self) -> &mut Self where Self: Sized { self } }
struct Map<F, G, I, O, O2, E>(F, G, PhantomData<(I, O, O2, E)>); impl<F: Parser<I, O, E>, G: FnMut(O) -> O2, I, O, O2, E> Parser<I, O2, E> for Map<F, G, I, O, O2, E> { fn pn(&mut self, i: &mut I) -> Res<O2, E> { let o = self.0.pn(i)?; Ok((self.1)(o)) } }
impl<'a, I: 'a, O, E, F> Parser<I, O, E> for F where F: FnMut(&mut I) -> Res<O, E> + 'a { fn pn(&mut self, i: &mut I) -> Res<O, E> { self(i) } }
fn trace<I: Stream, O, E>(_n: &'static str, mut p: impl Parser<I, O, E>) -> impl Parser<I, O, E> { move |i: &mut I| p.pn(i) }
fn delim<I: Stream, O1, O2, E, A: Parser<I, O1, E>, B: Parser<I, O2, E>>(mut a: A, mut b: B) -> impl Parser<I, O2, E> { trace("d", move |i: &mut I| { let _ = a.pn(i)?; b.pn(i) }) }
fn opt<I: Stream, O, E, P: Parser<I, O, E>>(mut p: P) -> impl Parser<I, Option<O>, E> { trace("opt", move |i: &mut I| Ok(p.pn(i).ok())) }
fn one<'i>(i: &mut Input<'i>) -> Res<&'i str, String> { Ok(&i.0 .0[..1]) }
fn two<'i>(input: &mut Input<'i>) -> Res<usize, String> { trace("array", move |input: &mut Input<'i>| { delim(one, one.map(|s| s.len())).pn(input) }).pn(input) }
fn three<'i>(input: &mut Input<'i>) -> Res<usize, String> { if let Some(x) = opt(one).pn(input)? { return Ok(x.len()); } delim(one, two).pn(input) }
fn main() { let mut i = St(Lo("abc"), 1); println!("{:?} {:?}", two(&mut i), three(&mut i)); }
