#![feature(trait_alias)]
trait B<A> = B<Option<A>>; fn foo<T: B<i32>>() {} fn main() {}
