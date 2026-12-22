// Enums in registers whose discriminants are not signed, or are, as i128 and u128.
#[derive(Copy, Clone)] #[repr(u64)] enum V { M = u64::MAX, N = 1 }
#[derive(Copy, Clone)] #[repr(i64)] enum W { M = -1, N = 1 }
#[derive(Copy, Clone)] #[repr(u8)] enum S { M = 255, N = 1 }
const C: u128 = V::M as u128; const D: i128 = V::M as i128; const E: i128 = W::M as i128; const G: i128 = S::M as i128;
fn f(v: V, w: W, s: S) -> [bool; 4] { [v as u128 == u64::MAX as u128, v as i128 == u64::MAX as i128, w as i128 == -1, s as i128 == 255] }
fn main() { assert!(C == u64::MAX as u128); assert!(D == u64::MAX as i128); assert!(E == -1); assert!(G == 255); for x in f(V::M, W::M, S::M) { assert!(x); }
 assert!(V::M as u128 == u64::MAX as u128); let v = V::M; assert!(v as i128 == u64::MAX as i128); let _ = (V::N, W::N, S::N); }
