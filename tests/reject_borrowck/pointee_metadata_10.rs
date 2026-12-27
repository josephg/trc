// lifetime
#![feature(ptr_metadata)]  use std::ptr::{DynMetadata, Pointee, metadata, from_raw_parts}; pub trait Tr<U> {} pub struct Gx<T: ?Sized> { a: u8, f: T } pub fn mi<T: Pointee<Metadata = U> + ?Sized, U>() {}
fn a19<'a>(o: &'a &'a u8) -> &'static u8 { unsafe { std::ptr::read(o) } } //~ ERROR
fn main() {}
