trait Foo<const N: usize> {
    fn myfun(&self) -> usize;
}
trait Bar<const N: usize>: Foo<N> {}
struct FooType<const N: usize>;
impl<const N: usize> Foo<N> for FooType<N> {
    fn myfun(&self) -> usize {
        N
    }
}
impl<const N: usize> Bar<N> for FooType<N> {}
fn any<const N: usize>(x: &dyn Foo<N>) -> usize {
    x.myfun()
}
fn three(x: &dyn Foo<3>) -> usize {
    x.myfun()
}
fn below<T: ?Sized + Foo<3>>(x: &T) -> usize {
    x.myfun()
}
fn above(x: &dyn Bar<3>) -> usize {
    below(x)
}
fn main() {
    let foo = FooType::<3> {};
    println!("{} {} {} {} {}", three(&foo), any(&foo), any(&FooType::<7>), below(&foo), above(&foo));
}
