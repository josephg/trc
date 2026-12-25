// `derive(Clone)` asks for `T: Clone`, so an impl for an argument without a size is not in its way.
use std::marker::PhantomData;
#[derive(Clone, Debug)]
struct Node<T: ?Sized>(Box<T>);
impl<T: Clone> Clone for Node<[T]> { fn clone(&self) -> Self { println!("slice"); Node(self.0.clone()) } }
#[derive(Clone)]
struct Ph<T: ?Sized>(PhantomData<T>, u8);
impl Clone for Ph<str> { fn clone(&self) -> Self { println!("str"); Ph(self.0, self.1 + 1) } }
fn twice<T: Clone>(t: &T) -> T { t.clone().clone() }
fn all<T: Clone>(n: &Node<[T]>) -> usize { n.clone().0.len() }
fn main() {
    let n: Node<[u8]> = Node(vec![1, 2].into());
    println!("{:?} {:?} {}", twice(&n), twice(&Node(Box::new(5u8))), all(&n));
    println!("{} {}", twice(&Ph::<str>(PhantomData, 1)).1, twice(&Ph::<u8>(PhantomData, 1)).1);
    println!("{}", vec![Ph::<str>(PhantomData, 1)].clone()[0].1);
}
