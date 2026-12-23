#![feature(trait_alias)]
trait A = Iterator; fn f(_: impl A) {} fn main() { f(()) }
