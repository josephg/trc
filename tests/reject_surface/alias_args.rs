#![feature(trait_alias)]
trait A = Clone; fn f<T: A<u8>>(_: T) {} fn main() {}
