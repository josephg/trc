use std::mem::*;
#[repr(transparent)] #[derive(Debug, Clone, Copy, PartialEq)] enum E { V(f32) }
#[repr(transparent)] #[derive(Debug, Clone, Copy, PartialEq)] enum G<T> { V { z: (), x: T } }
#[repr(transparent)] #[derive(Debug, Clone, Copy, PartialEq)] enum U { V }
#[repr(transparent)] #[derive(Clone, Copy)] struct S(E);
extern "C" fn c(a: E, b: G<u8>, u: G<E>) -> E { let E::V(x) = a; let G::V { x: y, .. } = b; let G::V { x: E::V(z), .. } = u; E::V(x + y as f32 + z) }
fn r(a: G<[u64; 3]>, k: S) -> G<[u64; 3]> { let G::V { x, .. } = a; let S(E::V(f)) = k; G::V { z: (), x: [x[0] + 1, x[1], f as u64] } }
fn main() {
    println!("{} {} {} {}", size_of::<E>(), size_of::<G<u64>>(), size_of::<Option<G<&u8>>>(), size_of::<U>());
    println!("{:?}", c(E::V(1.5), G::V { z: (), x: 7 }, G::V { z: (), x: E::V(2.0) }));
    let f: extern "C" fn(f32, u8, f32) -> f32 = unsafe { transmute(c as extern "C" fn(E, G<u8>, G<E>) -> E) }; println!("{}", f(0.5, 3, 1.0));
    let g: fn([u64; 3], f32) -> [u64; 3] = unsafe { transmute(r as fn(G<[u64; 3]>, S) -> G<[u64; 3]>) }; println!("{:?} {:?}", g([1, 2, 3], 9.0), r(G::V { z: (), x: [4, 5, 6] }, S(E::V(8.0))));
    let u = U::V; println!("{:?} {:?}", u, unsafe { transmute::<U, ()>(u) });
}
