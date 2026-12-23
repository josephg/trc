use std::mem::{ManuallyDrop, MaybeUninit};
struct W<T: Copy>(T); struct P<T>(*const T, usize); struct A<T>(Option<ManuallyDrop<T>>);
const fn a<T: Copy>(v: Option<T>, o: T) -> T { match v { Some(x) => x, None => o } }
const fn b<T>(v: T) -> ManuallyDrop<T> { ManuallyDrop::new(v) }
const fn c<T>(v: P<T>) -> usize { v.1 }
const fn d<T: Copy>(v: W<T>) -> T { v.0 }
const fn e<T>(v: T) -> (i32, T) { (1, v) }
const fn f<T, const N: usize>(v: &[T; N], i: usize) -> &T { let r = &v[i]; r }
const fn g<T>(v: T, k: i32) -> T { let mut i = 0; while i < k { i += 1; } v }
const fn h<T>(a: T) -> [T; 1] { [a] }
const fn i<T: Copy>(a: [T; 2]) -> T { let [x, _] = a; x }
const fn j<T>(v: A<T>) -> bool { v.0.is_some() }
const fn k<T>(v: T) -> Option<T> { let o = Some(v); o }
fn main() { println!("{} {} {} {} {:?} {} {}", a(Some(1u8), 2), *b(3), c(P(&1u8, 4)), d(W(5)), e(7), f(&[1, 2], 1), g(9, 3));
  println!("{:?} {} {} {:?}", h(1), i([4, 5]), j(A(Some(ManuallyDrop::new(1)))), k("x")); }
