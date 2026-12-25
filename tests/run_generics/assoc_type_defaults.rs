#![feature(associated_type_defaults)]
trait Foo<T: Default + ToString>: Sized {
    type Out: Default + ToString = T;
    type List = Vec<Self>;
    fn list(self) -> Self::List;
}
impl Foo<u32> for () {
    fn list(self) -> Vec<()> { vec![self] }
}
impl Foo<u64> for () {
    type Out = bool;
    fn list(self) -> Vec<()> { vec![] }
}
fn main() {
    println!("{} {}", <() as Foo<u32>>::Out::default().to_string(), <() as Foo<u64>>::Out::default().to_string());
    println!("{} {}", <() as Foo<u32>>::list(()).len(), <() as Foo<u64>>::list(()).len());
}
