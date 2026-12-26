// E0505
use std::ops::{Deref, DerefMut}; use std::cell::Cell; pub fn ds<T>(_: T) {}
pub trait Tr { fn n(&self) -> impl Iterator<Item = &String>; fn m(&self) -> impl std::future::Future<Output = &String>; } pub struct Ev { t: u8 } pub trait Rg { fn it(&self) -> impl Iterator<Item = &Ev>; }
fn b<T: Tr>(t: T) { let l = t.n().map(|x| x).next(); drop(t); ds(l); } //~ E0505
fn main() {}
