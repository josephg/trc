#![feature(trait_alias)]
trait A = PartialEq; fn f(_: &dyn A) {} fn main() {}
