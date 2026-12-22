// The intrinsics of core that need nothing from the compiler, by rustc's names.
#![feature(core_intrinsics)]
#![allow(internal_features)]
use core::intrinsics::*;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i64) { let mut b = [0u8; 20]; let mut n = 0; let mut u = x.unsigned_abs(); loop { b[n] = b'0' + (u % 10) as u8; n += 1; u /= 10; if u == 0 { break; } } if x < 0 { unsafe { putchar(45); } } while n > 0 { n -= 1; unsafe { putchar(b[n] as i32); } } unsafe { putchar(10); } }
fn main() {
    p(wrapping_add(200u8, 100) as i64); p(wrapping_sub(-128i8, 1) as i64); p(wrapping_mul(1u128 << 100, 1 << 27) as i64); p(saturating_add(i32::MAX, 5) as i64); p(saturating_sub(3u64, 5) as i64);
    unsafe {
        p(unchecked_add(3i16, 4) as i64); p(unchecked_sub(3i64, 4)); p(unchecked_mul(3u32, 4) as i64); p(unchecked_div(-9i32, 2) as i64); p(unchecked_rem(-9i128, 2) as i64); p(exact_div(12u8, 4) as i64); p(disjoint_bitor(8u16, 3) as i64);
        p(unchecked_shl(1u64, 33i8) as i64); p(unchecked_shr(-64i32, 3u128) as i64); assume(true);
        let mut x = 5; volatile_store(&mut x, 6); p(volatile_load(&x)); p(ctlz_nonzero(1u16) as i64); p(cttz_nonzero(8i64) as i64);
    }
    p(three_way_compare(3i8, 4) as i64); p(three_way_compare(4u64, 4) as i64); p(three_way_compare(5i128, -4) as i64);
    p(likely(true) as i64); p(unlikely(false) as i64); cold_path();
    const K: u32 = wrapping_add(u32::MAX, 3) + saturating_sub(5u32, 6); p(K as i64);
}
