#[cfg_attr(target_arch = "aarch64", target_feature(enable = "neon"))]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse2"))]
#[cfg_attr(target_family = "wasm", target_feature(enable = "simd128"))]
#[allow(unused)]
#[inline(always)]
fn a() {}
fn main() {}
