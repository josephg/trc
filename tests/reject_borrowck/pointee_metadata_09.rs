// lifetime
#![feature(ptr_metadata)]  use std::ptr::{DynMetadata, Pointee, metadata, from_raw_parts}; pub trait Tr<U> {} pub struct Gx<T: ?Sized> { a: u8, f: T } pub fn mi<T: Pointee<Metadata = U> + ?Sized, U>() {}
fn a18<'a, 'b>(o: &'a mut &'a u8, x: &'b u8) { unsafe { std::ptr::write(o, x) } } //~ ERROR
fn main() {}
