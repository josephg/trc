use lab::*; trait T { fn f(&self) -> u8; fn g(&self) -> u8 { 5 } }
struct S; impl S { fn f(&self) -> u8 { 1 } } impl T for S { fn f(&self) -> u8 { 2 } }
fn main() { show!(S.f(), S.g(), T::f(&S), <S as T>::f(&S), S::f(&S)); }
