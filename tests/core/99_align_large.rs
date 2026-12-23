// Alignments above 128, up to 2^29: in memory, in the frame, in statics.
use std::mem::{align_of, align_of_val, offset_of, size_of};
#[repr(align(256))] #[derive(Clone, Copy, Debug, PartialEq)] struct A(u8);
#[repr(align(4096))] #[derive(Clone)] struct P([u8; 5]);
#[repr(align(0x10000))] struct L(u32);
#[repr(align(536870912))] struct M;
#[repr(C)] struct C { a: u8, b: A, c: u8 }
#[repr(C, packed(256))] struct K { a: u8, b: [u64; 3] }
#[repr(align(512))] #[allow(dead_code)] enum E { X(u8), Y(u64) }
#[repr(align(1024))] union U { a: u8, b: u64 }
enum O { N, S(A), T(u16) }
struct D(A, u8);
impl Drop for D { fn drop(&mut self) { assert_eq!(&self.0 as *const A as usize % 256, 0); print!("drop {} ", self.1); } }
static S: A = A(7);
static Z: [[A; 4]; 8] = [[A(0); 4]; 8];
static mut V: P = P([1, 2, 3, 4, 5]);
trait T { fn at(&self) -> usize; fn n(&self) -> u32; }
impl T for A { fn at(&self) -> usize { self as *const A as usize } fn n(&self) -> u32 { self.0 as u32 } }
impl T for L { fn at(&self) -> usize { self as *const L as usize } fn n(&self) -> u32 { self.0 } }
struct W<X: ?Sized>(u8, X);
fn on<X>(x: &X) -> bool { x as *const X as usize % align_of::<X>() == 0 }
#[inline(never)]
fn many(a: A, b: u64, c: A, d: [u64; 9], p: P, f: f64) -> (A, u64, P) {
    assert!(on(&a) && on(&c) && on(&p));
    let x = A(a.0 + c.0);
    let y = [x, a, c];
    assert!(on(&x) && on(&y));
    (y[(b % 3) as usize], b + d.iter().sum::<u64>() + f as u64, p)
}
fn deep(n: u32) -> u32 { let l = P([n as u8; 5]); assert!(on(&l)); if n == 0 { 0 } else { deep(n - 1) + l.0[4] as u32 } }
fn main() {
    println!("{} {} {} {}", size_of::<A>(), align_of::<P>(), size_of::<L>(), align_of::<M>());
    println!("{} {} {} {}", size_of::<C>(), offset_of!(C, b), offset_of!(C, c), size_of::<M>());
    println!("{} {} {}", size_of::<K>(), align_of::<K>(), offset_of!(K, b));
    println!("{} {} {} {}", size_of::<E>(), align_of::<E>(), size_of::<U>(), align_of::<U>());
    println!("{} {} {} {}", size_of::<O>(), align_of::<O>(), size_of::<Option<A>>(), size_of::<D>());
    println!("{} {}", on(&S), on(&Z));
    unsafe { V.0[1] += 5; println!("{} {:?}", on(&*&raw const V), (*&raw const V).0); }
    let (a, b, p) = many(A(1), 4, S, [1; 9], P([9; 5]), 2.5);
    println!("{:?} {} {:?} {} {}", a, b, p.clone().0, on(&a), on(&p));
    println!("{}", deep(20));
    let l = Box::new(L(77));
    println!("{} {}", on(&*l), l.0);
    let v: Vec<Box<dyn T>> = vec![Box::new(A(3)), l];
    for x in &v { println!("{} {} {}", align_of_val(&**x), x.at() % align_of_val(&**x), x.n()); }
    let w: Box<W<dyn T>> = Box::new(W(1, A(5)));
    println!("{} {} {}", w.1.at() % 256, w.1.n(), align_of_val(&*w) + w.0 as usize);
    let o = [O::N, O::S(A(8)), O::T(9)];
    for o in &o { match o { O::N => println!("n"), O::S(a) => println!("{:?} {}", a, on(a)), O::T(x) => println!("{x}") } }
    let d = D(A(1), 2);
    let f = move || d.1 + 1;
    println!("{}", f());
    let g = Some(D(A(2), 3));
    if let Some(D(a, n)) = &g { println!("{} {}", on(a), n); }
    let u = U { b: 258 };
    println!("{} {}", on(&u), unsafe { u.a });
    let r = std::panic::Location::caller().line();
    println!("{}", r > 0);
}
