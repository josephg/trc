// Constants with bytes that are not set, but that nobody reads, and values that only look odd.
use std::mem::{transmute, ManuallyDrop, MaybeUninit};
#[derive(Clone, Copy)] #[repr(C)] union U { a: u8, b: u32, c: [u8; 8], n: () }
const A: U = U { a: 7 }; const B: U = A; const C: [U; 3] = [A, U { n: () }, U { b: 0x01020304 }];
const D: u8 = unsafe { B.a + C[0].a + C[2].c[0] };
#[derive(Clone, Copy)] struct P { x: u8, y: u64, z: u16 }
const PS: [P; 3] = [P { x: 1, y: 2, z: 3 }; 3]; const PC: P = { let mut p = PS[1]; p.y += 5; let q = p; q };
const M: MaybeUninit<u64> = MaybeUninit::uninit(); const M2: [MaybeUninit<u16>; 4] = { let mut m = [MaybeUninit::uninit(); 4]; m[1] = MaybeUninit::new(9); m };
const M3: u16 = unsafe { M2[1].assume_init() };
const fn part() -> U { let mut u = U { n: () }; u.a = 200; let v = u; v }
static S: U = part(); const Z: [u32; 1000] = [0; 1000];
const F: f32 = unsafe { transmute(0x3f80_0000u32) }; const BO: bool = unsafe { transmute(1u8) }; const CH: char = unsafe { transmute(0x41u32) }; const ARR: [u8; 4] = unsafe { transmute(0x01020304u32) };
#[derive(Clone, Copy, PartialEq, Debug)] #[repr(u8)] enum E { X = 3, Y = 9 }
const EN: E = unsafe { transmute(9u8) }; const O: [Option<u64>; 2] = [None, Some(4)]; const O2: Option<u64> = { let o = O[0]; o };
const DANG: &[u64] = unsafe { std::slice::from_raw_parts(8 as *const u64, 0) }; const DU: &() = unsafe { &*(1 as *const ()) }; const RAW: *const u32 = 16 as *const u32;
const FP: fn(u8) -> U = { const fn f(a: u8) -> U { U { a } } f }; const STR: &str = unsafe { transmute::<&[u8], &str>(&[104, 105]) };
const SUB: &[u8] = { let s: &[u8] = &[1, 2, 3, 4]; unsafe { std::slice::from_raw_parts(s.as_ptr().wrapping_add(2), 2) } };
struct G<T>(T); impl<T: Copy> G<T> { const N: MaybeUninit<T> = MaybeUninit::uninit(); const L: [Option<T>; 2] = [None; 2]; }
const MD: ManuallyDrop<Option<u32>> = ManuallyDrop::new(None);
const LEN: [u8; { let a = 1; a } + { let b = 2; b }] = [5; 3];
fn main() {
    assert!(D == 7 + 7 + 4 && PC.y == 7 && PC.x == 1 && PC.z == 3 && M3 == 9 && Z[999] == 0 && LEN[2] == 5);
    unsafe { let u = S; assert!(u.a == 200); let m = M; let _ = &m; assert!(C[2].b == 0x01020304); let mut c = C; c[1].b = 5; assert!(c[1].b == 5); }
    assert!(F == 1.0 && BO && CH == 'A' && ARR[0] == 4 && EN == E::Y && EN != E::X && O[1] == Some(4) && O2.is_none() && DANG.len() == 0 && *DU == () && RAW as usize == 16);
    assert!(unsafe { FP(6).a } == 6 && STR == "hi" && SUB == [3, 4] && G::<u8>::L[1].is_none() && MD.is_none()); let _ = G::<u32>::N;
}
