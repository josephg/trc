// What an impl says of a type may hang on the impl itself: on its constant, or on another impl of the trait.
trait Block {
    type Bytes: AsRef<[u8]>;
    const SIZE: usize;
    const FIRST: Self::Bytes;
}
impl Block for () {
    type Bytes = [u8; Self::SIZE];
    const SIZE: usize = 4;
    const FIRST: [u8; Self::SIZE] = [1, 2, 3, 4];
}

trait HasProvider<T: ?Sized> {}
trait Provider<M> {
    type Interface: ?Sized;
}
struct Connection;
impl<M> Provider<M> for Connection {
    type Interface = u8;
}
struct Service;
impl<M: HasProvider<u8>> Provider<M> for Service {
    type Interface = str;
}
struct Module;
impl HasProvider<<Connection as Provider<Self>>::Interface> for Module {}
impl HasProvider<<Service as Provider<Self>>::Interface> for Module {}

fn main() {
    println!("{:?}", <() as Block>::FIRST.as_ref());
}
