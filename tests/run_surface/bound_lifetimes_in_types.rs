// `for<'a>` in fn pointers and objects: which types are the same, by `TypeId`, by impls and by what a body infers.
use std::any::{type_name, Any, TypeId};
use std::fmt;
struct S<'a>(&'a str);
struct P<'a, T>(&'a T, T);
fn id<T: 'static>(_: &T) -> TypeId { TypeId::of::<T>() }
fn plain<'a>(x: &'a u8, _: &u8) -> &'a u8 { x }
fn of_s(x: S<'_>) -> usize { x.0.len() }
fn show(x: &u8, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "<{x}>") }
struct By(fn(&u8, &mut fmt::Formatter<'_>) -> fmt::Result);
impl fmt::Display for By { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { (self.0)(&7, f) } }
trait Which { fn which(&self) -> &'static str; }
impl Which for fn(&'static u8) { fn which(&self) -> &'static str { "static" } }
impl Which for for<'a> fn(&'a u8) { fn which(&self) -> &'static str { "any" } }
type Two = for<'x, 'y> fn(&'y u8, &'x u8) -> &'y u8;
fn call(f: &dyn Fn(&u8) -> u8, g: Box<dyn for<'a> Fn(&'a [u8], S<'a>) -> &'a u8>) -> u8 { f(&1) + *g(&[5, 6], S("")) }
fn main() {
    let two: Two = plain;
    let other: for<'q> fn(&'q u8, &u8) -> &'q u8 = two;
    println!("{} {}", id(&two) == id(&other), *other(&4, &5));
    let list: Vec<for<'q> fn(&'q u8, &u8) -> &'q u8> = vec![two, plain, |x, _| x];
    println!("{}", list.iter().map(|f| *f(&2, &3) as u32).sum::<u32>());
    println!("{}", TypeId::of::<fn(&'static u8)>() == TypeId::of::<fn(&u8)>());
    println!("{}", TypeId::of::<dyn Fn(&u8)>() == TypeId::of::<dyn for<'b> Fn(&'b u8)>());
    println!("{}", TypeId::of::<fn(S<'static>)>() == TypeId::of::<fn(S)>());
    println!("{}", TypeId::of::<fn(P<'_, u8>)>() == TypeId::of::<for<'a> fn(P<'a, u8>)>());
    println!("{}", TypeId::of::<fn(&u8, &u8)>() == TypeId::of::<for<'a> fn(&'a u8, &'a u8)>());
    let any: Box<dyn Any> = Box::new(of_s as fn(S<'_>) -> usize);
    println!("{} {}", any.is::<fn(S<'static>) -> usize>(), any.downcast_ref::<for<'a> fn(S<'a>) -> usize>().unwrap()(S("abc")));
    fn a(_: &u8) {}
    println!("{} {}", (a as for<'a> fn(&'a u8)).which(), (a as fn(&'static u8)).which());
    println!("{}", By(show));
    let mut made: Vec<(&str, Box<dyn Fn(&mut Vec<u8>, &u8)>)> = vec![("push", Box::new(|l, x| l.push(*x)))];
    made.push(("clear", Box::new(|l, _| l.clear())));
    let mut l = vec![];
    for (name, f) in &made { f(&mut l, &9); println!("{name} {l:?}"); }
    println!("{}", call(&|x| *x + 1, Box::new(|l, _| &l[1])));
    println!("{}", type_name::<Two>().len() > 0);
}
