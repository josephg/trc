// The sizes of a `transmute` are checked where the body is, as far as they are known there.
#![allow(unused)]
use std::mem::transmute;
struct W<T>(T); struct Q<T>(*const T, usize);
fn a<T>(t: T) -> T { unsafe { transmute::<T, T>(t) } }
fn b<T>(t: &T) -> usize { unsafe { transmute(t) } }
fn c<T: Iterator>(t: &[T::Item]) -> (usize, usize) { unsafe { transmute(t) } }
fn d<T>(t: Q<T>) -> [usize; 2] { unsafe { transmute(t) } }
fn e<const N: usize>(t: [u8; N]) -> [i8; N] { t.map(|x| unsafe { transmute(x) }) }
fn main() {
    println!("{} {} {:?}", a(1), b(&2) != 0, c::<std::ops::Range<u8>>(&[1, 2]).1);
    println!("{} {:?}", d(Q(&1, 7))[1], e([1, 255]));
    let k = 5u8; let f = move || k; let u: u8 = unsafe { transmute(f) }; let g = || 1; let v: () = unsafe { transmute(g) };
    let x: Option<&u8> = unsafe { transmute(0usize) }; let y: Option<u32> = unsafe { transmute(0u64) };
    let z = || { let r: [u8; 4] = unsafe { transmute(1.5f32) }; r };
    println!("{u} {v:?} {x:?} {y:?} {:?} {:?}", z(), unsafe { transmute::<&str, &[u8]>("ab") });
}
