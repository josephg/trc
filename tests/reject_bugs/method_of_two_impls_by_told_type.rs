// Both impls may be meant: the bounds of the first hold.
use std::marker::PhantomData;
struct Port<K, V>(K, PhantomData<V>);
trait Reads {
    type Out;
}
impl Reads for i32 {
    type Out = u32;
}
trait Signed {}
impl Signed for u32 {}
impl<K, V: Signed> Port<K, V>
where
    K: Reads<Out = V>,
{
    fn name(&self) -> &str {
        "signed"
    }
}
impl Port<i32, u64> {
    fn name(&self) -> &str {
        "unsigned"
    }
}
fn main() {
    let port: Port<i32, _> = Port(1, PhantomData);
    println!("{}", port.name()); //~ ERROR
}
