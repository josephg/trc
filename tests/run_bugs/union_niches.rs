// A field of a union gives no niche, whatever it holds; what holds a union keeps those of its other fields. No values, no room.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num__(n: i128) { if n < 0 { unsafe { putchar(45); } return num__(-n); } if n >= 10 { num__(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
macro_rules! println { ($s:literal) => { unsafe { putchar(46); } }; ($s:literal, $($e:expr),+) => {{ $( { let v__ = $e; num__(v__ as i128); unsafe { putchar(32); } } )+ unsafe { putchar(10); } }}; }
use std::{cell::{Cell, UnsafeCell}, mem::{size_of, align_of, ManuallyDrop, MaybeUninit}};
#[derive(Clone, Copy)] union B { b: bool } #[derive(Clone, Copy)] union R { r: &'static u8 } #[derive(Clone, Copy)] union My<T: Copy> { u: (), v: T }
#[repr(C)] union Rc { a: [u8; 5], b: u16 } #[repr(align(16))] union Al { a: u8 } #[repr(packed)] union Pk { a: u32, b: [u8; 5] } #[repr(packed(2))] union P2 { a: u32, b: u8 }
enum Never {} union Nv { n: ManuallyDrop<Never>, x: u8 } struct T1(u64, Never); struct T2 { a: u8, n: Never, b: u32 } enum E1 { A(u64, Never), B } enum E2 { A(Never, u32), B(u16) } struct Gn<T>(u64, T);
struct S1 { u: My<bool>, b: bool } struct S2 { u: B, r: &'static u8 } enum E3 { A(My<&'static u8>, bool), B, C } enum E4 { A(B), B } struct Uz(My<Cell0>); #[derive(Clone, Copy)] struct Cell0;
union C { c: ManuallyDrop<Cell<i32>>, n: () } union Cr { c: ManuallyDrop<Option<Cell<i32>>>, n: i32 }
const UC: C = C { n: () }; const RC: Option<&'static B> = Some(&B { b: true }); static SB: Option<B> = Some(B { b: true }); static SN: Option<B> = None; static SR: [Option<R>; 2] = [None, Some(R { r: &7 })];
const KM: Option<MaybeUninit<bool>> = Some(MaybeUninit::uninit()); const KD: Option<ManuallyDrop<&u8>> = Some(ManuallyDrop::new(&9)); const KN: Option<ManuallyDrop<&u8>> = None;
const TB: u8 = unsafe { std::mem::transmute(My::<bool> { v: true }.v) }; const PUN: u32 = unsafe { Fi { f: 1.0 }.i }; union Fi { f: f32, i: u32 }
macro_rules! sz { ($($t:ty),*) => { $( println!("", size_of::<$t>(), align_of::<$t>(), size_of::<Option<$t>>(), size_of::<Option<Option<$t>>>()); )* } }
#[inline(never)] fn is<T>(x: &Option<T>) -> i32 { match x { Some(_) => 1, None => 0 } } #[inline(never)] fn id<T>(x: T) -> T { x }
fn main() {
    sz!(B, R, My<bool>, My<&u8>, ManuallyDrop<&u8>, ManuallyDrop<bool>, MaybeUninit<bool>, MaybeUninit<&u8>, Rc, Al, Pk, P2, Nv, T1, T2, E1, E2, Gn<Never>, (Never, u64), (u64, Never), (u8, Never, u32), S1, S2, E3, E4, Uz, C, Cr, [B; 3], (B, bool), Option<B>, Result<B, bool>);
    println!("", is(&id(Some(B { b: true }))), is(&id(None::<B>)), is(&SB), is(&SN), is(&SR[0]), is(&SR[1]), is(&KM), is(&KD), is(&KN), is(&RC), TB, PUN);
    println!("", unsafe { *SR[1].unwrap().r }, unsafe { SB.unwrap().b as i32 }, ***KD.as_ref().unwrap());
    let mut o = Some(My::<bool> { v: false }); if let Some(m) = &mut o { m.v = true; } println!("", is(&o), unsafe { o.unwrap().v as i32 }); o = None; println!("", is(&o));
    for e in [E3::A(My { v: &5 }, true), E3::B, E3::C, E3::A(My { u: () }, false)] { println!("", match e { E3::A(_, true) => 1, E3::B => 2, E3::C => 3, E3::A(m, false) => { unsafe { m.u }; 4 } }); }
    let x = &UC; let y = Cr { c: ManuallyDrop::new(Some(Cell::new(4))) }; unsafe { y.c.as_ref().unwrap().set(6); println!("", y.c.as_ref().unwrap().get()); }
    println!("", match (E4::A(B { b: false }), E4::B) { (E4::A(b), E4::B) => unsafe { b.b as i32 }, _ => 9 });
}
