use std::marker::ConstParamTy_; //~ ERROR
fn f<T: ConstParamTy_>() {}
fn main() {}
