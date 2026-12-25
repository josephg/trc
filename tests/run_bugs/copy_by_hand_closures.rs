#[derive(Clone, Debug)] #[allow(dead_code)] enum Text<S> { S(S), Digit(u32, u32) }
struct Any<I>(std::marker::PhantomData<fn() -> I>); impl<I> Copy for Any<I> {} impl<I> Clone for Any<I> { fn clone(&self) -> Self { *self } }
struct Filter<A, F> { a: A, f: F } impl<A: Copy, F: Copy> Copy for Filter<A, F> {} impl<A: Clone, F: Clone> Clone for Filter<A, F> { fn clone(&self) -> Self { Filter { a: self.a.clone(), f: self.f.clone() } } }
struct Lab<A, L, F> { a: A, f: F, p: std::marker::PhantomData<L> }
impl<A, L, F> Copy for Lab<A, L, F> where A: Copy, F: Copy {} impl<A: Clone, L, F: Clone> Clone for Lab<A, L, F> { fn clone(&self) -> Self { Lab { a: self.a.clone(), f: self.f.clone(), p: self.p } } }
#[derive(Copy, Clone)] struct Map<A, F> { a: A, f: F }
trait P: Sized { type Out; fn go(&self, n: u32) -> String; fn filter<F: Fn(&u32) -> bool>(self, f: F) -> Filter<Self, F> { Filter { a: self, f } } fn lab<L, F: Fn() -> L>(self, f: F) -> Lab<Self, L, F> { Lab { a: self, f, p: std::marker::PhantomData } } fn map<E, F: Fn(E) -> E>(self, f: F) -> Map<Self, F> where Self: Has<E> { Map { a: self, f } } }
trait Has<E> {} impl<T, E> Has<E> for T {}
impl<I> P for Any<I> { type Out = I; fn go(&self, n: u32) -> String { format!("any{n}") } }
impl<A: P, F: Fn(&u32) -> bool> P for Filter<A, F> { type Out = A::Out; fn go(&self, n: u32) -> String { format!("{}{}", self.a.go(n), (self.f)(&n)) } }
impl<A: P, L: std::fmt::Debug, F: Fn() -> L> P for Lab<A, L, F> { type Out = A::Out; fn go(&self, n: u32) -> String { format!("{}{:?}", self.a.go(n), (self.f)()) } }
impl<A: P, F: Fn(String) -> String> P for Map<A, F> { type Out = A::Out; fn go(&self, n: u32) -> String { (self.f)(self.a.go(n)) } }
fn digits<I>(r: u32) -> impl P<Out = I> + Copy { Any::<I>(std::marker::PhantomData).filter(move |c: &u32| *c < r).lab(move || Text::<()>::Digit(0, r)).map(move |mut e: String| { e.push_str(&format!("{:?}", Text::<()>::Digit(1, r))); e }) }
fn main() { let d = digits::<u8>(10); let e = d; println!("{} {}", d.go(3), e.go(12)); }
