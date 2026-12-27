// lifetime
#![feature(ptr_metadata)]  use std::ptr::{DynMetadata, Pointee, metadata, from_raw_parts}; pub trait Tr<U> {} pub struct Gx<T: ?Sized> { a: u8, f: T } pub fn mi<T: Pointee<Metadata = U> + ?Sized, U>() {}
fn m1<T: ?Sized>(p: *const T) -> Box<T> { loop {} } fn a13<'a>(o: *const (dyn Tr<u8> + 'a)) -> Box<dyn Tr<u8> + 'static> { m1(o) } //~ ERROR
fn main() {}
