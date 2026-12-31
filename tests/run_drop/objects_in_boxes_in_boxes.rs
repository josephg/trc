// A box of an object in a struct in a box: all of its words are copied.
use std::any::Any;
struct E1 { a: [u64; 4], c: Box<dyn Any + Send> }
struct E2 { a: [u64; 4], c: Box<dyn Any> }
struct E3 { a: [u64; 4], c: Box<u8> }
struct E4 { a: [u64; 4], c: Box<[u8]> }
#[inline(never)] fn d1(e: Box<E1>) { drop(e.c); println!("d1") }
#[inline(never)] fn d2(e: Box<E2>) { drop(e.c); println!("d2") }
#[inline(never)] fn d3(e: Box<E3>) { drop(e.c); println!("d3") }
#[inline(never)] fn d4(e: Box<E4>) { drop(e.c); println!("d4") }
#[inline(never)] fn d5(e: E1) -> Box<dyn Any + Send> { e.c }
#[inline(never)] fn d6(e: Box<E1>) -> Box<dyn Any + Send> { e.c }
#[inline(never)] fn d7(e: Box<E2>) -> Box<dyn Any> { e.c }
fn main() { d3(Box::new(E3 { a: [1; 4], c: Box::new(1) })); d4(Box::new(E4 { a: [1; 4], c: Box::new([1]) })); d2(Box::new(E2 { a: [1; 4], c: Box::new(1) })); d1(Box::new(E1 { a: [1; 4], c: Box::new(1) }));
 println!("{}", d5(E1 { a: [1; 4], c: Box::new(1u8) }).is::<u8>());  println!("{}", d7(Box::new(E2 { a: [1; 4], c: Box::new(1u8) })).is::<u8>()); println!("{}", d6(Box::new(E1 { a: [1; 4], c: Box::new(1u8) })).is::<u8>()); }
