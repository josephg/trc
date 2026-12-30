// Tiles of AMX and reads that share, by names that are unstable: they are only compiled.
#![feature(x86_amx_intrinsics, movrs_target_feature, avx10_target_feature)]
#![allow(dead_code)]
use std::arch::x86_64::*;
macro_rules! w { ($($f:literal $n:ident ($($a:ident: $t:ty),*) $(-> $r:ty)? = $e:expr;)*) => { $( #[no_mangle] #[inline(never)] #[target_feature(enable = $f)] pub unsafe fn $n($($a: $t),*) $(-> $r)? { $e } )* 
  fn main() { let a: &[*const ()] = &[$($n as *const ()),*]; std::hint::black_box(a); } } }
w! {
 "amx-tile" a1(p: *const u8, s: usize) = _tile_loadd::<3>(p, s);
 "amx-tile" a2(p: *mut u8, s: usize) = _tile_stored::<5>(p, s);
 "amx-tile" a3() = _tile_zero::<7>();
 "amx-tile" a4(p: *const u8) = _tile_loadconfig(p);
 "amx-tile" a5() = _tile_release();
 "amx-int8" a6() = _tile_dpbssd::<1,2,3>();
 "amx-int8" a7() = _tile_dpbuud::<7,6,5>();
 "amx-complex" a8() = _tile_cmmimfp16ps::<4,0,2>();
 "amx-fp16" a9() = _tile_dpfp16ps::<0,1,2>();
 "amx-movrs" b1(p: *const u8, s: usize) = _tile_stream_loaddrs::<2>(p, s);
 "movrs" b2(p: *const i16) -> i16 = _movrs_i16(p);
 "movrs" b3(p: *const i64) -> i64 = _movrs_i64(p);
 "amx-avx512,avx10.2" b4(r: u32) -> __m512i = _tile_movrow::<6>(r);
 "amx-avx512,avx10.2" b5() -> __m512i = _tile_movrowi::<6, 5>();
 "amx-avx512,avx10.2" b6() -> __m512 = _tile_cvtrowd2psi::<1, 9>();
}
