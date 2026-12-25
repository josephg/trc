// `Copy` by an impl that asks for an associated type which only another impl tells, of a type with parameters in it. As in zerocopy.
use std::marker::PhantomData;
trait Kind { const NAME: &'static str; }
struct Shared; struct Alone;
impl Kind for Shared { const NAME: &'static str = "shared"; }
impl Kind for Alone { const NAME: &'static str = "alone"; }
trait At {} struct Any; impl At for Any {}
trait Both { type Kind: Kind; type At: At; }
impl<A: Kind, B: At> Both for (A, B) { type Kind = A; type At = B; }
struct Outer<I>(I); impl<I: Both<Kind = Shared>> Both for Outer<I> { type Kind = I::Kind; type At = I::At; }
struct Ptr<'a, T: ?Sized, I: Both> { p: &'a T, how: PhantomData<I> }
impl<T: ?Sized, I: Both<Kind = Shared>> Copy for Ptr<'_, T, I> {}
impl<T: ?Sized, I: Both<Kind = Shared>> Clone for Ptr<'_, T, I> { fn clone(&self) -> Self { *self } }
impl<'a, T: ?Sized, I: Both> Ptr<'a, T, I> { fn new(p: &'a T) -> Self { Ptr { p, how: PhantomData } } fn get(self) -> &'a T { self.p } fn name(self) -> &'static str { I::Kind::NAME } }
trait Valid { fn valid<A: At>(c: Ptr<'_, Self, (Shared, A)>) -> bool; }
struct Pair<O>(u8, u16, PhantomData<O>);
impl<O> Valid for Pair<O> { fn valid<A: At>(c: Ptr<'_, Self, (Shared, A)>) -> bool { c.get().0 > 1 && c.get().1 > 2 } }
fn twice<T: ?Sized, A: At>(c: Ptr<'_, T, Outer<(Shared, A)>>) -> (usize, &'static str) { (size_of_val(c.get()) + size_of_val(c.get()), c.name()) }
fn main() {
    let x = Pair::<String>(2, 3, PhantomData);
    println!("{} {}", Pair::valid(Ptr::<_, (Shared, Any)>::new(&x)), Pair::valid(Ptr::<_, (Shared, Any)>::new(&Pair::<u8>(2, 2, PhantomData))));
    println!("{:?} {}", twice(Ptr::<_, Outer<(Shared, Any)>>::new("abc")), Ptr::<_, (Alone, Any)>::new("abc").name());
}
