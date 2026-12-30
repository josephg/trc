#![feature(type_alias_impl_trait)]
type P<T> = impl Sized; #[define_opaque(P)] fn f<T>(_: T) -> P<T> { 4u32 }
fn main() { let _ = f(1u8); println!("a"); }
