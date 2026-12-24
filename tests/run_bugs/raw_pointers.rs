// What the checks of debug builds (core/src/ubchk.rs) must let pass.
use std::mem::transmute;
#[repr(C)] #[derive(Clone, Copy, Debug)] struct P { a: u32, b: u16, c: u64 }
#[repr(C, packed)] #[derive(Clone, Copy)] struct K { a: u8, b: u32 }
#[repr(C, align(8))] struct A([u8; 64]);
#[repr(u8)] #[derive(Debug, Clone, Copy)] enum E { A, B, C }
#[repr(i16)] #[derive(Debug)] enum N { A = -5, B = 7, C = 300 }
#[repr(u64)] #[derive(Debug)] enum Big { A = u64::MAX, B = 5 }
const fn get<T: Copy>(p: *const T) -> T { unsafe { *p } }
const X: u32 = get(&5); const Y: u32 = unsafe { let p = &[1u32, 2, 3] as *const [u32; 3] as *const u32; *p + *p.add(2) + (*p.add(1)) };
const Z: &u16 = unsafe { &*(&9u16 as *const u16) }; static S: P = unsafe { *(&P { a: 1, b: 2, c: 3 } as *const P) };
const F: E = unsafe { transmute(2u8) };
#[inline(never)] fn id<T>(x: T) -> T { x }
fn list(mut p: *const Node) -> u64 { let mut n = 0; unsafe { while !p.is_null() { n = n * 10 + (*p).v; p = (*p).next; } } n }
struct Node { v: u64, next: *const Node }
fn main() {
    let mut a = A([0; 64]);
    let at = |n: usize| -> *mut u8 { unsafe { (&raw const a as *mut u8).add(n) } };
    let odd = id(at(1));
    unsafe {
        // A place that is only named, or whose address is taken.
        let p = odd as *const P; let _ = *p; let q = &raw const (*p).c; let r = std::ptr::addr_of!(*p); println!("{} {}", q as usize & 7, r as usize & 7);
        *(odd as *mut u16 as *mut u8) = 3; println!("{}", (*(odd as *const [u8; 7]))[0]);
        *(odd as *mut K) = K { a: 1, b: 0x01020304 }; let k = *(odd as *const K); println!("{} {:x}", k.a, { k.b }); println!("{}", { (*(odd as *const K)).b });
        println!("{:?}", get(id(0usize) as *const ())); let u = &*(id(8usize) as *const ()); println!("{u:?}");
        let z = get(id(0usize) as *const [u32; 0]); println!("{z:?}");
        let w: *const [u16] = std::ptr::slice_from_raw_parts(at(2) as *const u16, 3); println!("{} {}", (&*w).len(), (*w)[1]);
        let d: *const dyn std::fmt::Debug = &E::B; println!("{:?}", &*d);
        let s: *const str = "abc"; println!("{}", &*s);
        let p = id(at(8)) as *mut P; *p = P { a: 1, b: 2, c: 3 }; (*p).a += 1; (*p).c = (*p).a as u64 * 5; { let r = &mut *p; r.b = 9; } println!("{:?} {}", *p, (*p).b);
        match *p { P { a: 2, ref c, .. } => println!("{c}"), _ => println!("other") }
    }
    let l = Node { v: 1, next: &Node { v: 2, next: &Node { v: 3, next: std::ptr::null() } } }; println!("{}", list(&l));
    println!("{X} {Y} {Z} {:?} {:?}", S, F);
    unsafe {
        let e: E = transmute(id(2u8)); println!("{e:?}"); let n: N = transmute(id(300u16)); println!("{n:?}"); let n: N = transmute(id(-5i16)); println!("{n:?}");
        let b: Big = transmute(id(u64::MAX)); println!("{b:?}"); let o: Option<&u8> = transmute(id(0usize)); println!("{o:?}"); let o: Option<bool> = transmute(id(2u8)); println!("{o:?}");
        let o: std::cmp::Ordering = transmute(id(-1i8)); println!("{o:?}");
    }
}
