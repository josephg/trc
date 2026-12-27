// lifetime
#![feature(ptr_metadata)]  use std::ptr::{DynMetadata, Pointee, metadata, from_raw_parts}; pub trait Tr<U> {} pub struct Gx<T: ?Sized> { a: u8, f: T } pub fn mi<T: Pointee<Metadata = U> + ?Sized, U>() {}
fn a2<'a>(o: &'a (dyn Tr<u8> + 'a)) -> DynMetadata<dyn Tr<u8> + 'static> { metadata(o) } //~ ERROR
fn main() {}
