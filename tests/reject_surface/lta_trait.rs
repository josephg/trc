// E0794
struct S; trait T { fn f<'a>(x: &'a u8) {} } impl T for S {} fn main() { <S as T>::f::<'static>(&1); }
