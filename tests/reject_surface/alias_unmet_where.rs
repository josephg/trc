#![feature(trait_alias)]
trait A<T> = where T: Clone; struct S; fn f<T, U: A<T>>(_: T, _: U) {} fn main() { f(S, 1) }
