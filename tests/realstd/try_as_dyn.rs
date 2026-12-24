// `try_as_dyn`: does the type behind a reference implement a trait, asked when the program is built?
#![feature(try_as_dyn)]
use std::any::{try_as_dyn, try_as_dyn_mut};
use std::fmt::{Debug, Display};
trait Named { fn name(&self) -> String; fn grow(&mut self) {} }
impl Named for i32 { fn name(&self) -> String { format!("i32 {self}") } fn grow(&mut self) { *self += 1; } }
impl<T: Named + 'static> Named for Vec<T> { fn name(&self) -> String { self.iter().map(|x| x.name()).collect::<Vec<_>>().join("+") } }
struct Plain;
#[derive(Debug)]
struct Shown(#[allow(dead_code)] u8);
fn show<T: 'static>(t: &T) -> String {
    let d = try_as_dyn::<T, dyn Debug>(t).map(|d| format!("{d:?}"));
    let p = try_as_dyn::<T, dyn Display>(t).map(|d| format!("{d}"));
    let n = try_as_dyn::<T, dyn Named>(t).map(|d| d.name());
    let s = try_as_dyn::<T, dyn Debug + Send>(t).is_some();
    format!("{d:?} {p:?} {n:?} {s}")
}
fn grow<T: 'static>(mut t: T) -> T { if let Some(n) = try_as_dyn_mut::<T, dyn Named>(&mut t) { n.grow(); } t }
fn main() {
    println!("{}", show(&5));
    println!("{}", show(&"text"));
    println!("{}", show(&vec![1, 2]));
    println!("{}", show(&vec!["a"]));
    println!("{}", show(&Plain));
    println!("{}", show(&Shown(3)));
    println!("{}", show(&std::rc::Rc::new(1)));
    println!("{} {}", grow(4), grow("same"));
}
