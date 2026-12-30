// The capacity of a `Vec` is a number that can't be too large: such a type has what the number has.
use std::pin::Pin;
struct Buffer(Vec<u8>);
impl Buffer {
    fn all(self: Pin<&mut Self>) -> &[u8] {
        &self.get_mut().0
    }
}
fn both<T: Unpin + Send>(_: &T) -> usize {
    std::mem::size_of::<T>()
}
fn main() {
    let mut buffer = Buffer(vec![1, 2]);
    println!("{:?}", Pin::new(&mut buffer).all());
    println!("{} {}", both(&String::new()), both(&Some(std::time::Duration::ZERO)));
}
