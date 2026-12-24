use std::any::TypeId;
fn of<T: 'static>(_: &Vec<T>) -> TypeId { TypeId::of::<T>() }
type Any = for<'a> fn(&'a u8); type Stat = fn(&'static u8);
fn f(_: &u8) {}
fn main() {
    let (a, s): (Any, Stat) = (f, f);
    let mut v = vec![]; v.push(s); v.push(a); println!("{} {}", of(&v) == TypeId::of::<Stat>(), of(&v) == TypeId::of::<Any>());
    let l: [Stat; 2] = [a, s]; l[0](&1); l[1](&2);
    let w: Vec<Any> = vec![a, a]; println!("{}", of(&w) == TypeId::of::<Any>());
}
