// What needs no `unsafe`: raw pointers to fields of unions, to a `static mut` and to what is behind a raw pointer; fields of unions that are assigned.
#![allow(static_mut_refs)]
union U { a: u8, b: (u16, u8), c: V } #[derive(Clone, Copy)] union V { x: u32, y: f32 }
static mut S: [u8; 2] = [1, 2]; static mut W: U = U { a: 1 };
struct P { a: u8, u: U }
unsafe fn f() -> u8 { unsafe { S[0] } }
fn main() {
  let mut u = U { a: 1 }; u.b = (1, 2); u.b.1 = 3; u.c.x = 7; let p = &raw const u.a; let q = &raw mut u.c.x; let s = &raw const S; let w = unsafe { &raw mut W.a };
  let mut z = P { a: 1, u: U { c: V { x: 3 } } }; let pz = &raw mut z; let r = &raw const *pz; let pu = &raw mut z.u; let k = unsafe { &raw const (*pu).a }; let k2 = unsafe { &raw const (*pu).c.x };
  z.u.a = 9; (z.u).a = 8;
  unsafe { println!("{} {} {} {} {} {} {}", *p, *q, (*s)[1], *w, (*r).a, *k, *k2); println!("{}", (|| f())()); }
  let U { a: _ } = u; let c = || unsafe { f() }; println!("{} {}", c(), z.a);
}
