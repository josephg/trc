// `for<'a> fn(T::This<'a>)` is `fn(u32)` if the item does not use the lifetime: the bound of the method holds, and it
// is in the table of the object.
trait Id { type This<'a>; }
impl<T> Id for T { type This<'a> = T; }
trait Tr<T> {}
impl<T: Id> Tr<for<'a> fn(T::This<'a>)> for T {}
trait Method<T: Id> {
    fn first(&self) -> u8;
    fn call(&self) where T: Tr<for<'a> fn(T::This<'a>)>;
    fn last(&self) -> u8;
}
impl<T, U> Method<U> for T {
    fn first(&self) -> u8 { 1 }
    fn call(&self) { println!("reached"); }
    fn last(&self) -> u8 { 3 }
}
fn through<T: Id>(x: &dyn Method<T>) { x.call(); println!("{} {}", x.first(), x.last()); }
fn main() { through::<u32>(&()); through::<String>(&5); }
