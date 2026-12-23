// Fields of unions that are `ManuallyDrop`: changed only through a written `*`.
use std::mem::ManuallyDrop as M; union U1<T> { x: (), f: M<(T,)> } union U2<T> { x: (), f: (M<(T,)>,) } union V { x: (), v: M<Vec<u8>>, s: M<S> } struct S { a: Vec<u8>, m: M<Vec<u8>> }
fn main() { let mut u: U1<Vec<i32>> = U1 { x: () }; let mut v = V { x: () }; let mut s = S { a: vec![1], m: M::new(vec![2]) }; s.m.push(5); s.m[0] = 3;
  unsafe { std::ptr::write(&raw mut u.f, M::new((vec![],))); (*u.f).0 = vec![1]; (&mut (*u.f).0).push(2); println!("{:?} {}", u.f.0, u.f.0.len()); (*u.f).0.push(0);
    std::ptr::write(&raw mut v.v, M::new(vec![7])); (*v.v).push(1); println!("{} {} {:?}", v.v[0], v.v.len(), s.m); let f = &mut u.f; f.0.push(3); println!("{}", f.0.len()); let mut w: U2<u8> = U2 { f: (M::new((3,)),) }; (*w.f.0).0 = 4; println!("{}", w.f.0.0); M::drop(&mut u.f); } }
