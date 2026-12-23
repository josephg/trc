// All kinds of values in constants and statics that are fine, and must stay so with the checks for undefined behaviour.
use std::cell::{Cell, UnsafeCell}; use std::mem::{ManuallyDrop, MaybeUninit}; use std::marker::PhantomData;
#[derive(Clone, Copy, Debug, PartialEq)] enum Sh { C(f64), R { w: u8, h: u64 }, N, T((), u16) }
const SH: [Sh; 4] = [Sh::C(1.5), Sh::R { w: 1, h: 2 }, Sh::N, Sh::T((), 7)]; static SR: &[&Sh] = &[&SH[0], &Sh::N, &SH[1]];
const DEEP: &&&[Option<&str>; 3] = &&&[Some("a"), None, Some("")]; const EMPTY: &[Sh] = &[]; const ES: &str = "";
struct Z; #[repr(align(16))] struct Al(u8); const AL: &Al = &Al(3); const ZZ: &[Z; 3] = &[Z, Z, Z]; const PH: PhantomData<Sh> = PhantomData;
static CELL: Lk = Lk(UnsafeCell::new(None), Cell::new(3)); struct Lk(UnsafeCell<Option<u64>>, Cell<u8>); unsafe impl Sync for Lk {}
const W: u128 = 1 << 90; const WA: [(u8, u128); 2] = [(1, W), (2, !0)];
const FNS: [(&str, fn(i32) -> i32); 2] = [("a", inc), ("b", |x| x - 1)]; fn inc(x: i32) -> i32 { x + 1 }
const SW: (u8, u32) = { let mut a = (1, 2); let b = &mut a; b.1 = 9; (b.0, a.1) }; const LOOP: [Sh; 5] = { let mut a = [Sh::N; 5]; let mut i = 0; while i < 5 { a[i] = Sh::R { w: i as u8, h: 1 }; i += 2; } a };
static mut MU: [Option<Al>; 2] = [None, Some(Al(9))]; static SELF: Node = Node { next: Some(&SELF2), v: 1 }; static SELF2: Node = Node { next: Some(&SELF), v: 2 }; struct Node { next: Option<&'static Node>, v: u8 }
const MD: ManuallyDrop<(u8, u32)> = ManuallyDrop::new((1, 2)); const MU2: (u8, MaybeUninit<[u32; 4]>) = (1, MaybeUninit::uninit());
trait Tr: Sized { const V: Option<Self>; } impl Tr for bool { const V: Option<bool> = Some(true); }
const fn find(b: &[u8], x: u8) -> Option<usize> { let mut i = 0; while i < b.len() { if b[i] == x { return Some(i); } i += 1; } None } const FD: (Option<usize>, Option<usize>) = (find(b"abc", b'c'), find(b"abc", b'z'));
const LOOSE: ManuallyDrop<&i32> = unsafe { std::mem::transmute(4usize) }; const RAW: *const Sh = &SH[2]; const TUP: ((), (u8, ()), [(); 4]) = ((), (1, ()), [(); 4]); const CH: [char; 2] = ['\u{10FFFF}', '\0'];
struct RawS(*const u8, *const [u8]); unsafe impl Sync for RawS {} static RS: RawS = RawS(0 as *const u8, &[1u8, 2] as &[u8] as *const [u8]);
fn main() {
    assert!(SR.len() == 3 && *SR[2] == SH[1] && DEEP[0] == Some("a") && DEEP[1].is_none() && EMPTY.len() == 0 && ES.len() == 0 && AL.0 == 3 && ZZ.len() == 3 && W == 1 << 90 && WA[1].1 == !0);
    assert!((FNS[0].1)(1) == 2 && (FNS[1].1)(1) == 0 && SW == (1, 9) && LOOP[4] == Sh::R { w: 4, h: 1 } && LOOP[1] == Sh::N && SELF.next.unwrap().next.unwrap().v == 1 && CELL.1.get() == 3);
    assert!(MD.1 == 2 && MU2.0 == 1 && <bool as Tr>::V == Some(true) && FD == (Some(2), None) && CH[0] as u32 == 0x10FFFF && TUP.1.0 == 1 && RS.0 as usize == 0); let _ = (PH, RAW, LOOSE); unsafe { let p = &raw const MU; assert!((*p)[1].is_some()); let _ = &CELL.0; }
}
