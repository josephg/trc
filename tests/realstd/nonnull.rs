// NonNull as a word: steps, reads, comparisons, of types with and without a size, in constants, through fn pointers.
#![allow(dead_code)]
use std::{ptr::NonNull, fmt::Debug};
#[derive(Clone, Copy)] struct Big([u64; 3], u8);
fn genr<T: Debug + PartialEq + Copy, const N: usize>(a: &mut [T; N]) -> usize {
    let p = NonNull::from(&mut a[0]); let e = unsafe { p.add(N) }; let (mut q, mut n) = (p, 0);
    while q != e { print!("{:?} ", unsafe { q.as_ref() }); if q == p { n += 10; } q = unsafe { q.offset(1) }; n += 1; }
    unsafe { let mut l = e.sub(1); *l.as_mut() = *p.as_ref(); *p.as_ptr() = l.read(); } println!("{:?}", a); n
}
fn uns<T: ?Sized + Debug>(t: &T) { let p = NonNull::from(t); println!("{:?} {}", unsafe { p.as_ref() }, std::mem::size_of_val(&p)); let r: *const T = p.as_ptr(); println!("{:?}", unsafe { &*r }); let c: NonNull<u8> = p.cast(); println!("{}", unsafe { *c.as_ptr() }); println!("{}", p == NonNull::from(t)); }
fn side(n: &mut i32) -> NonNull<i32> { *n += 1; NonNull::from(n) }
static X: [u32; 3] = [7, 8, 9];
const P: NonNull<u32> = NonNull::from_ref(&X[1]);
const Q: bool = { let p = P; unsafe { *p.as_ref() == 8 && *p.cast::<i32>().add(1).as_ptr() == 9 } };
struct Z;
fn main() {
    println!("{}", genr(&mut [1u8, 2, 3])); println!("{}", genr(&mut [1.5f64, 2.5])); println!("{}", genr(&mut ["a", "b", "c"]));
    uns("abc"); uns(&[1u8, 2][..]); uns(&5u8); uns::<dyn Debug>(&6u8);
    let mut n = 0; let p = side(&mut n); let q = unsafe { side(&mut *p.as_ptr()) }; println!("{} {}", p == q, unsafe { *q.as_ref() });
    println!("{} {}", unsafe { *P.as_ref() }, Q);
    let mut b = [Big([1, 2, 3], 4), Big([5, 6, 7], 8)]; let mut p = NonNull::from(&mut b[0]); unsafe { println!("{} {}", p.add(1).as_ref().1, p.as_mut().0[2]); p = p.add(1); p.as_mut().1 += 1; } println!("{}", b[1].1);
    let z = [Z, Z, Z]; println!("{}", z.iter().count()); let v: Vec<u16> = (0..9).collect(); println!("{} {:?} {:?}", v.iter().rev().skip(2).map(|x| *x as u32).sum::<u32>(), v.iter().position(|x| *x == 4), v.iter().as_slice());
    let f: fn(NonNull<u8>) -> *mut u8 = NonNull::as_ptr; let c = 9u8; println!("{}", unsafe { *f(NonNull::from(&c)) });
    let l: Vec<NonNull<u8>> = vec![NonNull::from(&c); 2]; println!("{}", l.iter().map(|p| unsafe { *p.as_ref() } as u32).sum::<u32>()); let d = NonNull::<u64>::dangling(); println!("{}", d.as_ptr() as usize);
    println!("{}", NonNull::new(std::ptr::null_mut::<u8>()).is_none());
}
