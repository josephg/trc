// E0505
use std::ops::{Deref, DerefMut}; use std::cell::Cell; pub fn ds<T>(_: T) {}
pub trait Tr { fn n(&self) -> impl Iterator<Item = &String>; fn m(&self) -> impl std::future::Future<Output = &String>; } pub struct Ev { t: u8 } pub trait Rg { fn it(&self) -> impl Iterator<Item = &Ev>; }
fn e<S: Rg>(s: S) -> Option<u8> { let x = s.it().filter(|e| e.t == 1).next(); drop(s); x.map(|x| x.t) } //~ E0505
fn main() {}
