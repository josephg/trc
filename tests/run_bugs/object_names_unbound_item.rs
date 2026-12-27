// Of a supertrait like `Takes<T::V>` nothing is asked where there is an object, as it fixes no associated type.
trait Has {
    type V;
}
trait Takes<A> {
    fn len(&self) -> usize {
        std::mem::size_of::<A>()
    }
}
trait Callback<T: Has>: Takes<T::V> {}
trait Sum<T: Iterator>: Fn(T::Item) -> u32 {}
impl<T: Iterator, F: Fn(T::Item) -> u32> Sum<T> for F {}

struct Bar<T> {
    callback: Option<Box<dyn Callback<T>>>,
}
struct Adds<T: Iterator>(Box<dyn Sum<T>>);
impl<T: Iterator> Adds<T> {
    fn all(&self, l: T) -> u32 {
        l.map(|x| (self.0)(x)).sum()
    }
}

impl Has for u8 {
    type V = u16;
}
struct Two;
impl Takes<u16> for Two {}
impl Callback<u8> for Two {}

fn main() {
    let bar: Bar<u8> = Bar { callback: Some(Box::new(Two)) };
    println!("{}", bar.callback.unwrap().len());
    println!("{}", Adds(Box::new(|x: u32| x * 2)).all([1, 2, 3].into_iter()));
}
