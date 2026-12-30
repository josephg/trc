// edition: 2021
// What constants learn of types: variants, fields, arguments, fn pointers.
#![feature(type_info, field_projections, field_representing_type_raw)]
#![allow(dead_code, private_interfaces, improper_ctypes_definitions)]
use std::mem::type_info::*;
use std::any::TypeId;
struct S<'a, T, const N: usize> { a: &'a T, pub b: [u8; N], c: (u16, T) }
#[non_exhaustive] pub struct NE;
enum E<T> { A, B(u8, T), C { x: i64, #[allow(unused)] y: T } }
#[non_exhaustive] pub enum F { P, #[non_exhaustive] Q(u8) }
union U { a: u32, b: f32 }
fn id(t: TypeId) -> String { 
  for (i, n) in [(TypeId::of::<u8>(), "u8"), (TypeId::of::<i64>(), "i64"), (TypeId::of::<u16>(), "u16"), (TypeId::of::<u32>(), "u32"), (TypeId::of::<f32>(), "f32"), (TypeId::of::<[u8; 3]>(), "[u8;3]"), (TypeId::of::<&'static u8>(), "&u8"), (TypeId::of::<(u16, u8)>(), "(u16,u8)"), (TypeId::of::<usize>(), "usize"), (TypeId::of::<()>(), "()"), (TypeId::of::<str>(), "str"), (TypeId::of::<bool>(), "bool")] { if i == t { return n.into() } } "?".into() }
macro_rules! adt { ($t:ty) => {{ 
  const N: usize = const { of::<$t>().variants() };
  println!("{}: {N} variants, size {:?}, {:?} open {}", stringify!($t), const { of::<$t>().size() }, const { Type::of::<$t>().kind }, const { of::<$t>().non_exhaustive() });
  println!("  generics {:?}", const { of::<$t>().generics() }.iter().map(|g| match g { Generic::Lifetime(_) => "'".to_string(), Generic::Type(t) => id(t.ty), Generic::Const(c) => format!("const {}", id(c.ty)), _ => "?".into() }).collect::<Vec<_>>());
}}}
macro_rules! field { ($t:ty, $v:expr, $f:expr) => {{ const F: FieldId = const { of::<$t>().field($v, $f) }; 
  println!("  {}.{}.{}: {} of {} at {}", stringify!($t), $v, $f, const { F.name() }, id(const { F.type_id() }), const { F.offset() }); }}}
macro_rules! fields { ($t:ty: $($v:expr),*) => { $(println!("  variant {}: {} fields", $v, const { of::<$t>().fields($v) });)* } }
macro_rules! names { ($t:ty: $($v:expr),*) => { $(println!("  variant {}: {} open {}", $v, const { of::<$t>().variant($v).name() }, const { of::<$t>().variant($v).non_exhaustive() });)* } }
macro_rules! to { ($t:ty) => { println!("{} -> {:?} mut {}", stringify!($t), const { of::<$t>().points_to() }.map(id), const { of::<$t>().points_mutably() }) } }
macro_rules! el { ($t:ty) => { println!("{} [] {:?}", stringify!($t), const { of::<$t>().element_ty() }.map(id)) } }
macro_rules! fp { ($t:ty) => { match const { of::<$t>().function_ptr() } { None => println!("{} no fn", stringify!($t)), Some(f) => println!("{}: unsafe {} {:?} {:?} -> {} variadic {} {:?}", stringify!($t), f.is_unsafe(), f.abi(), f.inputs().iter().map(|t| id(*t)).collect::<Vec<_>>(), id(f.output()), f.is_variadic(), f.splatted()) } } }
fn main() {
  type S1 = S<'static, u8, 3>;
  adt!(S1); fields!(S1: 0); field!(S1, 0, 0); field!(S1, 0, 1); field!(S1, 0, 2);
  adt!(NE); fields!(NE: 0); adt!(E<u8>); fields!(E<u8>: 0, 1, 2); names!(E<u8>: 0, 1, 2); field!(E<u8>, 1, 1); field!(E<u8>, 1, 0); field!(E<u8>, 2, 0);
  adt!(F); names!(F: 0, 1); adt!(U); fields!(U: 0); field!(U, 0, 1);
  fields!((u8, i64): 0); field!((u8, i64), 0, 1);
  adt!(Option<u8>); names!(Option<u8>: 0, 1);
  to!(&'static u8); to!(&'static mut i64); to!(*const str); to!(*mut u32); to!(u8);
  el!([u8; 3]); el!([i64]); el!(u8);
  println!("{} {}", const { of::<[u8; 3]>().array_len() }, const { of::<i8>().is_signed() as u8 * 2 + of::<usize>().is_signed() as u8 });
  fp!(fn(u8, i64) -> u16); fp!(unsafe extern "C" fn(u8, ...)); fp!(extern "system" fn() -> bool); fp!(u8); fp!(extern "sysv64" fn(&'static u8));
  println!("{:?}", <std::field::FieldRepresentingType<E<u8>, 2, 0>>::default());
  println!("{:?}", <std::field::FieldRepresentingType<S1, 0, 1>>::default());
}
