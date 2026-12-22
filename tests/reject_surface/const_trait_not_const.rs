#![feature(const_trait_impl, const_ops)]
trait T {} struct S; const impl T for S {} fn main() {}
