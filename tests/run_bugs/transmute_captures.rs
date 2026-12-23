// What `transmute` makes of a reference is none to the captured place either; and the length of a raw slice is used.
use std::mem::{transmute, size_of_val as sz};
#[derive(Clone, Copy)] union U { a: u16, b: u64, c: [u32; 2] } #[derive(Clone, Copy)] #[repr(C)] struct S { x: u8, u: U }
fn main() {
    let (k, b) = (0x700000009u64, 5u16); let s = S { x: 1, u: U { b: 0x300000002 } }; let mut z = [1u16; 5];
    let c = move || unsafe { transmute::<&u64, &[u32; 2]>(&k)[1] }; println!("{} {}", c(), sz(&c));
    let c = move || unsafe { let r: &u8 = transmute(&b); *r }; println!("{} {}", c(), sz(&c));
    let c = move || unsafe { *transmute::<*const u16, *const u8>(&raw const b) }; println!("{} {}", c(), sz(&c));
    let c = move || unsafe { s.u.a }; println!("{} {}", c(), sz(&c));
    let c = || unsafe { s.u.c[1] }; println!("{} {}", c(), sz(&c) / sz(&0usize));
    let mut c = || unsafe { *transmute::<&mut [u16; 5], &mut [u32; 2]>(&mut z) = [7, 8]; }; c(); println!("{:?}", z);
    let c = move || { let r: &[u16] = &z; let p = r.as_ptr() as *const [u8; 4]; unsafe { (*p)[2] } }; println!("{} {}", c(), sz(&c));
    let p: *const [u16] = &raw const z; let c = move || unsafe { (&(*p))[1] + (*(p as *const [u16; 2]))[0] }; println!("{} {}", c(), sz(&c) / sz(&0usize));
    let c = move || { let p = &z as *const [u16; 5]; match unsafe { *(p as *const (u16, u16)) } { (a, b) => a + b } }; println!("{} {}", c(), sz(&c));
}
