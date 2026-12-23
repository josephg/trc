#![feature(trait_alias)]
trait A = Default; struct S; impl A for S {} fn main() {}
