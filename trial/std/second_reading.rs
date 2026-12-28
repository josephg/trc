// A generic body is read twice if arguments may have no size: in the second reading a pointer to `T` may be two words. What the first one has
// found out of types is wrong there. Both kinds of instances of each fn, and fns in between that share the types.
use std::fmt::Debug;
fn show<T: Debug + ?Sized>(x: &T) -> String { format!("<{x:?}>") }
fn size<T: ?Sized>(x: &T) -> usize { std::mem::size_of_val(x) }
fn hand<T: Debug + ?Sized>(x: &T, n: u8) -> (String, u8) { let y = x; (show(y), n + 1) }
fn sized<T: Debug>(x: &T) -> String { show(x) }
fn same<T: ?Sized>(x: &T, y: &T) -> bool { std::ptr::eq(x, y) }
fn pick<'a, T: ?Sized>(a: &'a T, b: &'a T, first: bool) -> &'a T { if first { a } else { b } }
fn boxed<T: Debug + ?Sized>(x: Box<T>) -> String { let r = &*x; show(r) }
fn main() {
    println!("{} {} {} {}", show("text"), show(&5u8), show(&[1, 2, 3][..]), show(&String::from("s"))); println!("{} {} {}", size("text"), size(&5u64), size(&[1u16, 2, 3][..]));
    println!("{:?} {:?} {}", hand("a", 1), hand(&'c', 2), sized(&"fat")); let (a, b) = ("one", "two"); println!("{} {} {}", same(a, a), same(a, b), same(&1, &2));
    println!("{} {} {}", pick(a, b, true), pick(a, b, false), pick(&1, &2, false)); println!("{} {}", boxed(Box::<str>::from("box")), boxed(Box::new(7)));
}
