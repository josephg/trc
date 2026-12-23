struct A; struct V<T, #[allow(unused)] B = A>(T, B);
type W = V<u8>; struct Q<#[cfg(any())] X, T = u8>(T);
fn main() { let v: V<i32> = V(3, A); let w: W = V(1, A); let q: Q = Q(5); println!("{} {} {}", v.0, w.0, q.0); }
