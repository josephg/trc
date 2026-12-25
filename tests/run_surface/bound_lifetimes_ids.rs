use std::any::{type_name, TypeId};
fn id<T: ?Sized + 'static>() -> TypeId { TypeId::of::<T>() }
fn of<T: 'static>(_: &T) -> TypeId { id::<T>() }
type Any = for<'a> fn(&'a u8) -> &'a u8; type Out = for<'a> fn(&'a u8) -> &'static u8; type Stat = fn(&'static u8) -> &'static u8;
trait As<'a, 'b> {}
fn main() {
    println!("{} {} {}", id::<Any>() == id::<Out>(), id::<Any>() == id::<Stat>(), id::<Out>() == id::<Stat>());
    println!("{} {}", id::<Any>() == id::<fn(&u8) -> &u8>(), id::<for<'x> fn(&'x u8)>() == id::<fn(&u8)>());
    println!("{} {}", id::<(Vec<Any>, Option<Stat>)>() == id::<(Vec<Stat>, Option<Any>)>(), id::<(Any, Stat)>() == id::<(Any, Stat)>());
    println!("{}", id::<dyn for<'a> As<'a, 'a>>() == id::<dyn for<'a> As<'a, 'static>>());
    println!("{}", id::<for<'a> fn(fn(&'a u8) -> &'a u8)>() == id::<fn(for<'a> fn(&'a u8) -> &'a u8)>());
    println!("{} {}", type_name::<Any>(), type_name::<Stat>());
    let (a, s): (Any, Stat) = (|x| x, |x| x); println!("{} {}", of(&a) == id::<Any>(), of(&s) == id::<Stat>());
}
