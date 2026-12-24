#![feature(const_trait_impl)]
const trait T {} fn g<X: [const] T>() {} fn main() {}
