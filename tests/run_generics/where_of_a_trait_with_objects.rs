// What `where` says in a trait of other types than `Self` is no matter of its methods: there are objects of the trait.
trait Has { type Assoc: ?Sized; }
trait Parent<T: ?Sized> {}
trait Tech where (): Has<Assoc = Self>, Self: Parent<<() as Has>::Assoc> { fn f(&self) -> u8 { 1 } }
impl Has for () { type Assoc = (); }
impl Parent<()> for () {}
impl Tech for () {}
fn object() -> Box<dyn Tech> { Box::new(()) }
fn main() { let _a = object(); println!("{}", ().f()); }
