// A fn that nobody can call still says what an opaque type is.
#![feature(type_alias_impl_trait)]
#![allow(dead_code)]
trait Tr {}
type Opaque<'a> where &'a (): Tr, = impl Sized + 'a;
#[define_opaque(Opaque)]
fn define<'a>() -> Opaque<'a> where &'a (): Tr { || {} }
fn main() { println!("ok"); }
