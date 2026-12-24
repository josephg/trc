#![feature(const_trait_impl)]
const trait A {} const trait B: [const] A {} struct S; impl A for S {} const impl B for S {} fn main() {}
