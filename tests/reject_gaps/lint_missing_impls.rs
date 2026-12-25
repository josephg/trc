#![deny(missing_debug_implementations, missing_copy_implementations)]
#![allow(dead_code)]
use std::fmt;

#[derive(Clone, Copy)]
pub struct NoDebug(u8); //~ ERROR type does not implement `Debug`
#[derive(Debug)]
pub struct NoCopy(u8); //~ ERROR type could implement `Copy`
#[derive(Debug)]
pub enum Plain { A, B(u8) } //~ ERROR type could implement `Copy`
#[derive(Debug, Clone, Copy)]
pub struct Both;
pub struct ByHand(String);
impl fmt::Debug for ByHand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("ByHand") }
}
pub struct Generic<T>(T); //~ ERROR type does not implement `Debug`
pub struct OnlyForOne<T>(T);
impl fmt::Debug for OnlyForOne<u8> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("OnlyForOne") }
}
#[derive(Debug)]
pub struct Large([u8; 257]);
#[derive(Debug)]
pub struct Handle(*const u8);
#[derive(Debug)]
pub struct Text(String);
#[derive(Debug)]
pub struct Dropped(u8);
impl Drop for Dropped { fn drop(&mut self) {} }
#[derive(Debug)]
pub struct Counter(u8);
impl Iterator for Counter { type Item = u8; fn next(&mut self) -> Option<u8> { None } }
#[derive(Debug)]
#[non_exhaustive]
pub struct Open { pub a: u8 }
#[derive(Debug)]
pub enum OpenVariant { #[non_exhaustive] A { a: u8 } }
#[allow(missing_debug_implementations, missing_copy_implementations)]
pub struct Quiet;
struct Private;
mod inner {
    pub struct Reached { pub a: u8 } //~ ERROR type does not implement `Debug`
    pub struct Unreached;
}
#[allow(missing_docs)]
pub fn reach() -> inner::Reached { inner::Reached { a: 1 } }
fn main() {}
