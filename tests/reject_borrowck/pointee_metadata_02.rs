// lifetime
#![feature(ptr_metadata)]  use std::ptr::{DynMetadata, Pointee, metadata, from_raw_parts}; pub trait Tr<U> {} pub struct Gx<T: ?Sized> { a: u8, f: T } pub fn mi<T: Pointee<Metadata = U> + ?Sized, U>() {}
fn a4<'a, 'b>(o: &'b Gx<dyn Tr<&'a u8> + 'a>) -> DynMetadata<dyn Tr<&'b u8> + 'b> { metadata(o) } //~ ERROR
fn main() {}
