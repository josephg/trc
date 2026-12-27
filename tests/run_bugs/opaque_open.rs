// What is behind the opaque type is a parameter, or ends in one: a length or not by instance.
use std::fmt::Debug;
use std::rc::Rc;
struct Tail<T: ?Sized> { before: u16, value: T }
fn pass<T: Debug + ?Sized>(x: Box<T>) -> Box<impl Debug + ?Sized> { x }
fn pass_twice<T: Debug + ?Sized>(x: Box<T>) -> Box<impl Debug + ?Sized> { pass(pass(x)) }
fn lend<T: Debug + ?Sized>(x: &T) -> &(impl Debug + ?Sized + use<'_, T>) { x }
fn lend_twice<T: Debug + ?Sized>(x: &T) -> &(impl Debug + ?Sized + use<'_, T>) { let y = lend(x); println!("{:?} {}", y, std::mem::size_of_val(y)); y }
fn count<T: Debug + ?Sized>(x: Rc<T>) -> Rc<impl Debug + ?Sized> { let y = x.clone(); println!("{:?}", &*x); y }
fn tail<T: Debug + ?Sized>(x: &Tail<T>) -> &(impl Debug + ?Sized + use<'_, T>) { &x.value }
fn change<T: Debug + ?Sized>(x: &mut T) -> &mut (impl Debug + ?Sized + use<'_, T>) { x }
fn both<T: Debug + ?Sized>(x: &T, y: Box<T>) -> (&(impl Debug + ?Sized + use<'_, T>), Box<impl Debug + ?Sized + use<T>>) { (x, y) }
fn recur<T: Debug + ?Sized>(n: u8, x: &T) -> &(impl Debug + ?Sized + use<'_, T>) { if n > 0 { println!("{n} {:?}", recur(n - 1, x)); } x }
fn choose<'a, T: Debug + ?Sized>(first: bool, x: &'a T, y: &'a T) -> &'a (impl Debug + ?Sized + use<'a, T>) { if first { x } else { y } }
trait As { fn it(&self) -> &(impl Debug + ?Sized); fn own(self: Box<Self>) -> Box<impl Debug + ?Sized>; }
impl<T: Debug + ?Sized> As for T { fn it(&self) -> &(impl Debug + ?Sized) { self } fn own(self: Box<Self>) -> Box<impl Debug + ?Sized> { self } }
fn show<T: Debug + ?Sized>(x: &T) { println!("= {:?} {}", x, std::mem::size_of_val(x)); }
fn all<T: Debug + ?Sized>(make: impl Fn() -> Box<T>) {
    show(&*pass(make()));
    show(&*pass_twice(make()));
    show(lend(&*make()));
    show(lend_twice(&*make()));
    { let x: Rc<T> = Rc::from(make()); show(&*count(x)); }
    show(change(&mut *make()));
    let x = make();
    let (a, b) = both(&*x, make());
    show(a);
    show(&*b);
    show(recur(2, &*x));
    show(choose(false, &*x, &*make()));
    show(x.it());
    show(&*make().own());
    let f = |x: Box<T>| pass(x);
    show(&*f(make()));
    let raw = lend(&*x) as *const _;
    show(unsafe { &*raw });
}
fn main() {
    all::<str>(|| "text".into());
    all::<[u16]>(|| vec![1, 2, 3].into());
    all::<dyn Debug>(|| Box::new(Some(7u8)));
    all::<u64>(|| Box::new(9));
    all::<()>(|| Box::new(()));
    let t: Box<Tail<[u8]>> = Box::new(Tail { before: 1, value: [4, 5] });
    show(tail(&*t));
    println!("{}", t.before);
    show(tail(&Tail { before: 2, value: "x" }));
}
