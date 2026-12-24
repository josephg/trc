// The place of a field that is an extern type in some instance only.
#![feature(extern_types, sized_hierarchy)]
extern "C" { type Opaque; }
struct S { i: i32, a: Opaque }
struct G<T: std::marker::PointeeSized> { i: u16, a: T }
#[inline(never)] fn g<T: std::marker::PointeeSized>(x: &G<T>) -> *const T { &x.a }
fn main() { let b = [1i32; 4]; let x: &G<Opaque> = unsafe { &*(&b as *const _ as *const G<Opaque>) }; println!("{}", x.i); println!("{} {}", unsafe { *g(&G { i: 1, a: 7usize }) }, unsafe { (&*g(&G { i: 1, a: [1u8, 2] } as &G<[u8]>)).len() }); println!("{:?}", g(x)); }
