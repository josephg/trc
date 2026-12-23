// Items in a block come before parameters of the fn with the same name.
struct Foo<X> { x: Box<X> }
impl<Bar> Foo<Bar> { fn foo(&self) -> i32 { type Bar = i32; let a: Bar = 42; a } }
fn g<T>(_: T) -> u8 { struct T(u8); let t = T(5); { enum T { A, B } let _ = T::A; let _ = T::B; } fn h<U>(u: U) -> U { type U = u8; let _: U = 3; u } t.0 + h(1) }
fn k<T>(t: T) -> T { { trait T { fn z(&self) -> u8 { 4 } } impl T for u8 {} println!("{}", 1u8.z()); } let x: T = t; x }
fn main() { println!("{} {} {}", Foo::<u8> { x: Box::new(1) }.foo(), g(""), k(6)); println!("{} {}", n1::<3>(), n2::<u8>()); }
fn n1<const N: usize>() -> usize { let a = N; { const N: usize = 7; return a * 100 + N + [0u8; N].len(); } }
#[allow(unused)] fn n2<T: Default>() -> T { fn z() { type T = u8; } if false { struct T; return n2::<_>(); } T::default() }
