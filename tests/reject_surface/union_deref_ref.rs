use std::mem::ManuallyDrop as M; union U1<T> { x: (), f: M<(T,)> } union U2<T> { x: (), f: (M<(T,)>,) } union V { x: (), v: M<Vec<u8>>, s: M<S> } struct S { a: Vec<u8>, m: M<Vec<u8>> }
#[allow(unused)] fn f(mut u: U1<Vec<u8>>, mut w: U2<Vec<u8>>, mut v: V) { unsafe { let _ = &mut w.f.0.0; } }
fn main() {}
