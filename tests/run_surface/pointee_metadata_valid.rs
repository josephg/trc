#![feature(ptr_metadata)]  use std::ptr::{DynMetadata, Pointee, metadata, from_raw_parts}; pub trait Tr<U> {} pub struct Gx<T: ?Sized> { a: u8, f: T } pub fn mi<T: Pointee<Metadata = U> + ?Sized, U>() {}
fn a1<'a>(o: &'a (dyn Tr<u8> + 'a)) -> DynMetadata<dyn Tr<u8> + 'a> { metadata(o) }
fn a3<'a, 'b>(o: &'b Gx<dyn Tr<&'a u8> + 'a>) -> DynMetadata<dyn Tr<&'a u8> + 'a> { metadata(o) }
fn a5(o: &(u8, [u8])) -> usize { metadata(o) }
fn a8<'a, T: ?Sized>(o: &'a T) -> <T as Pointee>::Metadata { metadata(o) }
fn m1<T: ?Sized>(p: *const T, x: &T) {} fn a14<'a>(o: &'a (dyn Tr<u8> + 'a), x: &(dyn Tr<u8> + 'static)) { m1(o, x) }
fn a16<'a>(o: &'a mut &'a u8) -> *mut &'a u8 { let mut p = std::ptr::null_mut(); p = o; p }
fn a17<'a>(o: &'a mut &'a u8, x: &'a u8) { unsafe { std::ptr::write(o, x) } }
fn a20<'a>(o: &'a &'a u8) -> &'a u8 { unsafe { std::ptr::read(o) } }
fn main() {}
