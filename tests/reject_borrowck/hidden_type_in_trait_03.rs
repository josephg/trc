// E0597
use std::ops::{Deref, DerefMut}; use std::cell::Cell; pub fn ds<T>(_: T) {}
pub trait Tr { fn n(&self) -> impl Iterator<Item = &String>; fn m(&self) -> impl std::future::Future<Output = &String>; } pub struct Ev { t: u8 } pub trait Rg { fn it(&self) -> impl Iterator<Item = &Ev>; }
fn j() -> impl Deref<Target = impl Sized> { let s = 1; &s } //~ E0515
fn main() {}
