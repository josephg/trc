// Vectors: how large and how aligned they are, alone and inside of other types, and as values that travel.
#![feature(repr_simd)]
#![allow(non_camel_case_types, dead_code)]
use std::mem::{align_of, offset_of, size_of, transmute};
#[repr(simd)] #[derive(Clone, Copy)] struct V<T, const N: usize>([T; N]);
#[repr(simd)] #[derive(Clone, Copy)] struct u8x16([u8; 16]);
#[repr(simd)] #[derive(Clone, Copy)] struct f64x4([f64; 4]);
#[repr(simd, packed)] #[derive(Clone, Copy)] struct Tight([u32; 3]);
struct Mixed { a: u8, v: u8x16, b: u8, w: Option<f64x4> }
#[repr(C)] struct Ordered { a: u8, v: V<u32, 4>, b: u8, w: V<u16, 4>, c: u8 }
enum E { None, One(V<i32, 4>), Two(u8, u8x16) }
static S: u8x16 = u8x16([7; 16]);
const K: [V<f32, 2>; 2] = [V([1.5, 2.5]), V([-1.0, 0.25])];
fn list(v: u8x16) -> [u8; 16] { unsafe { transmute(v) } }
fn many(a: V<u32, 4>, x: u8, b: f64x4, y: f32, c: Tight) -> f64 {
    let (a, b): ([u32; 4], [f64; 4]) = unsafe { (transmute(a), transmute(b)) };
    let c: [u32; 3] = unsafe { transmute(c) };
    a.iter().sum::<u32>() as f64 + x as f64 + b.iter().sum::<f64>() + y as f64 + c[2] as f64
}
fn back<T: Copy>(x: T, n: u32) -> T { if n == 0 { x } else { back(x, n - 1) } }
fn main() {
    macro_rules! say { ($($t:ty),*) => { $(println!("{} {} {}", stringify!($t), size_of::<$t>(), align_of::<$t>());)* } }
    say!(V<u8, 1>, V<u8, 3>, V<u8, 5>, V<u16, 4>, V<i32, 3>, V<u64, 2>, V<f32, 8>, V<f64, 8>, V<*const u8, 2>, u8x16, f64x4, Tight, Mixed, Ordered, E, Option<V<u8, 8>>, [V<u32, 3>; 2], (u8, V<u64, 4>));
    println!("{} {} {}", offset_of!(Ordered, v), offset_of!(Ordered, w), offset_of!(Ordered, c));
    let m = Mixed { a: 1, v: back(S, 3), b: 2, w: Some(back(f64x4([1.0, 2.0, 3.0, 4.0]), 2)) };
    println!("{} {} {:?}", m.a, m.b, list(m.v));
    if let Some(w) = m.w { println!("{}", many(V([1, 2, 3, 4]), 5, w, 0.5, Tight([1, 2, 1000]))); }
    let f = many as fn(V<u32, 4>, u8, f64x4, f32, Tight) -> f64;
    println!("{}", back(f, 1)(V([10; 4]), 1, f64x4([0.25; 4]), 1.0, Tight([0; 3])));
    for e in [E::None, E::One(V([-1, 2, -3, 4])), E::Two(9, u8x16([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]))] {
        match e { E::None => println!("none"), E::One(v) => println!("{:?}", unsafe { transmute::<_, [i32; 4]>(v) }), E::Two(x, v) => println!("{x} {:?}", list(v)) }
    }
    println!("{:?} {}", unsafe { transmute::<_, [[f32; 2]; 2]>(K) }, &raw const S as usize % 16);
    let b: Vec<Box<f64x4>> = (0..5).map(|i| Box::new(f64x4([i as f64; 4]))).collect();
    println!("{}", b.iter().all(|x| &raw const **x as usize % 32 == 0));
    let c = move |i: usize| list(m.v)[i];
    println!("{}", c(15));
}
