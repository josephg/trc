#![feature(const_trait_impl, const_ops)]
trait T {} const fn f<X: [const] T>() {} fn main() {}
