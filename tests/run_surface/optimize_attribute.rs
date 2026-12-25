// `#[optimize]` is stable since 1.101; `#[inline(always)]` may stand beside `#[target_feature]`.
#[optimize(size)] fn a(x: u32) -> u32 { let f = |y: u32| y + x; f(2) }
#[optimize(speed)] fn b(x: u32) -> u32 { x * 3 }
#[optimize(none)] fn c(x: u32) -> u32 { x + 4 }
struct S; impl S { #[optimize(none)] fn m(&self) -> u8 { 1 } }
#[optimize(none)] async fn d() -> u8 { 5 }
#[cfg(target_arch = "x86_64")] #[inline(always)] #[target_feature(enable = "sse2")] fn e(x: u32) -> u32 { x + 1 }
#[cfg(target_arch = "aarch64")] #[inline(always)] #[target_feature(enable = "neon")] fn e(x: u32) -> u32 { x + 1 }
#[cfg(target_arch = "wasm32")] fn e(x: u32) -> u32 { x + 1 }
fn main() { let _ = d(); println!("{} {} {} {} {}", a(1), b(2), c(3), S.m(), unsafe { e(1) }); }
#[optimize(none)] #[inline(never)] #[allow(dead_code)] fn beside_never() {}
#[inline] #[optimize(speed,)] #[allow(dead_code)] fn beside_inline() {}
#[doc = concat!("a", "b")] #[allow(unused)] macro_rules! documented { () => {} }
