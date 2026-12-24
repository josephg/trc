// A closure captures a place as what it is, and not as what a raw pointer to it is cast to.
#![allow(invalid_reference_casting)]
#[derive(Clone, Copy, Debug)] struct P { a: u32, b: u32, c: [u8; 6] }
fn size<T>(_: &T) -> usize { std::mem::size_of::<T>() }
fn main() {
    let (k, l, m) = (9u64, [1u32, 2, 3, 4], [7u8; 3]);
    let c = move |x: u64| { let i = unsafe { &raw const *(&raw const k as *const u128) }; (i as usize == 0) as u64 ^ k ^ x }; println!("{} {}", c(1), size(&c));
    let c = move || unsafe { *(&raw const k as *const u32) }; println!("{} {}", c(), size(&c));
    let c = move || { let p = &raw const l as *const [u16; 8]; unsafe { (*p)[2] as u64 + *(p as *const u8) as u64 } }; println!("{} {}", c(), size(&c));
    let c = move || unsafe { *(&l[1] as *const u32 as *const u16) }; println!("{} {}", c(), size(&c));
    let c = || unsafe { *(&l as *const _ as *const [u32; 2]) }; println!("{:?}", c());
    let c = move || unsafe { &*(&m as *const [u8; 3] as *const [u8; 2]) }[1]; println!("{} {}", c(), size(&c));
    let mut p = P { a: 1, b: 2, c: [3; 6] }; let q = &p;
    let c = move || unsafe { (*(q as *const P as *const [u32; 2]))[1] }; println!("{} {}", c(), size(&c) == size(&q));
    let c = move || unsafe { *(&raw const p.b as *const u8) }; println!("{}", c());
    let mut c = || { let r = &raw mut p.c as *mut u32; unsafe { r.write_unaligned(0x05050505); *(r as *mut u8) += 1; } }; c(); c(); println!("{:?}", p);
    let mut c = || unsafe { *(&mut p.a as *mut u32 as *mut u16) = 8; let r = &mut *(&raw mut p.b as *mut u16); *r += 1; }; c(); println!("{:?}", p);
    let r = &raw mut p; let c = move |x| unsafe { (*r).a += x; (*(r as *mut [u32; 2]))[1] += 1; (*r).b }; println!("{} {} {}", c(1), c(2), size(&c) == size(&r)); println!("{:?}", p);
    let mut v = vec![1u32, 2]; let mut c = move || { let p = v.as_mut_ptr() as *mut u64; unsafe { *p = 5; } v[0] + v[1] }; println!("{}", c());
    let mut n = 5u64; let mut c = move || { unsafe { *(&raw mut n as *mut u8) += 1; } n }; println!("{} {} {n}", c(), c());
    let r = &mut n; let mut c = || { unsafe { *(r as *mut u64 as *mut u8) += 1; } }; c(); c(); println!("{n}");
    let c = move || { let r = &k; let i = unsafe { &raw const *(r as *const u64 as *const u128) }; (i as usize == 0) as u64 ^ *r }; println!("{} {}", c(), size(&c));
    let c = move |i: usize| { let r = &l; let s = &r[1]; (unsafe { *(s as *const u32 as *const [u32; 2]) })[i] }; println!("{} {}", c(1), size(&c));
    let c = move || { let r = &m; match r { q => unsafe { (*(q as *const _ as *const [u8; 2]))[1] } } }; println!("{} {}", c(), size(&c));
    let t: [u8; 8] = std::array::from_fn(|i| unsafe { *(&raw const n as *const u8).add(i) }); println!("{t:?}");
}
