#[cfg_attr(target_arch = "aarch64", target_feature(enable = "sha3"))] #[cfg_attr(target_arch = "x86_64", target_feature(enable = "avx2"))] fn f() {} fn c(f: impl Fn()) { f() } fn main() { c(f); }
