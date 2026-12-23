#![feature(trait_alias)]
trait A = Iterator; fn f(_: &dyn A) {} fn main() {}
