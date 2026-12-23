#![feature(adt_const_params, const_param_ty_trait)]
#![allow(incomplete_features)]
union U { a: u8 }
impl PartialEq for U { fn eq(&self, _: &U) -> bool { true } }
impl Eq for U {}
impl std::marker::ConstParamTy_ for U {}
fn main() {}
