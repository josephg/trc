struct A<const N: usize>; impl A<3> { fn g() {} } fn main() { A::<4>::g(); }
