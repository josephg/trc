// From crates.io: eq by impl.
#[derive(Debug)] struct U<S>(S);
impl<A: AsRef<str>, B: AsRef<str>> PartialEq<U<B>> for U<A> { fn eq(&self, o: &U<B>) -> bool { self.0.as_ref() == o.0.as_ref() } }
struct C<S>(Result<S, U<S>>);
impl<A: AsRef<str>, B: AsRef<str>> PartialEq<C<B>> for C<A> { fn eq(&self, o: &C<B>) -> bool { match (&self.0, &o.0) { (&Ok(ref x), &Err(ref y)) => &U(x.as_ref()) == y, (&Err(ref x), &Ok(ref y)) => x == &U(y.as_ref()), _ => false } } }
fn main() { println!("{} {}", C(Ok("a")) == C(Err(U("a".to_string()))), C(Err(U("a"))) == C(Ok("b".to_string()))); }
