// lifetime
#![feature(ptr_metadata)]  use std::ptr::{DynMetadata, Pointee, metadata, from_raw_parts}; pub trait Tr<U> {} pub struct Gx<T: ?Sized> { a: u8, f: T } pub fn mi<T: Pointee<Metadata = U> + ?Sized, U>() {}
fn a15<'a>(o: &'a mut &'a u8) -> *mut &'static u8 { std::convert::identity::<*mut _>(o) } //~ ERROR
fn main() {}
