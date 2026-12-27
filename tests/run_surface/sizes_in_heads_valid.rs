// `?Sized` parameters in the heads of impls and types, all as they should be; and constants of impls with bounds.
trait A {
    const NAME: &'static str = "a";
    fn size(&self) -> usize;
}
trait B: A {
    fn twice(&self) -> usize {
        self.size() * 2
    }
}
struct Q<T: ?Sized>(Box<T>);
impl<T: ?Sized> A for Q<T> {
    fn size(&self) -> usize {
        std::mem::size_of_val(&*self.0)
    }
}
impl<T: ?Sized> B for Q<T> {}

struct Wants<T: A>(T);
struct Holds<T: ?Sized>(Wants<Q<T>>);

struct Named<T>(T);
impl<T: A> Named<T> {
    const LEN: usize = T::NAME.len();
    const FULL: &'static str = T::NAME;
}
fn len<T: A>() -> usize {
    Named::<T>::LEN + Named::<Q<T>>::LEN
}
impl Named<u8> {
    const OTHER: u8 = 7;
}

fn main() {
    let held = Holds(Wants(Q::<[u16]>(vec![1, 2, 3].into_boxed_slice())));
    println!("{} {}", held.0 .0.size(), held.0 .0.twice());
    println!("{} {}", len::<Q<str>>(), Named::<Q<u8>>::FULL);
    println!("{}", Named::<u8>::OTHER);
}
