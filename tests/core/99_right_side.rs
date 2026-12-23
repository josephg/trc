// `==` says nothing of its right side where the left type has several impls: a block there keeps its own type. And `Borrow` of a box.
use std::{borrow::{Borrow, BorrowMut}, pin::Pin};
fn b<K: Borrow<Q> + Ord, Q: ?Sized + Ord + std::fmt::Debug>(k: K, q: &Q) { println!("{:?} {}", k.borrow(), k.borrow() == q); }
fn text() -> String { "abab".into() }
fn main() {
    let l = text(); assert_eq!(text(), unsafe { l.get_unchecked(0..4) }); println!("{} {} {}", text() == { "abab" }, text() == if l.len() > 9 { "" } else { "abab" }, l == text()); println!("{}", vec![1, 2] == { [1, 2] });
    b(Box::new(0), &0); b(vec![0], &[0][..]); b(Box::<str>::from("a"), "a"); let mut x = Box::new(3); *BorrowMut::<i32>::borrow_mut(&mut x) += 1; println!("{x} {:?}", Pin::<Box<str>>::default());
}
