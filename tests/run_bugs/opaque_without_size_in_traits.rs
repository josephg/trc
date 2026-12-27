// What a fn of a trait gives, with an `impl Trait + ?Sized`, keeps its length in a fn for any such type.
use std::fmt::Debug;
trait Give { fn give(&self) -> Box<impl Debug + ?Sized>; }
impl Give for u8 { fn give(&self) -> Box<impl Debug + ?Sized> { let x: Box<[u8]> = vec![*self; 2].into(); x } }
fn show<X: Debug + ?Sized>(x: &X) { println!("{:?}", x) }
fn ask<T: Give>(x: &T) { let a = x.give(); println!("{}", std::mem::size_of_val(&*a)); show(&*a); let b = &*a; println!("{:?}", b); println!("{:?}", &b); println!("{:?}", a); println!("{:?}", &*a);}
fn main() { ask(&3u8); }
