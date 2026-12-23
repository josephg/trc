#![feature(trait_alias)]
trait O {} trait A = O + Sized; fn f(_: &dyn A) {} fn main() {}
