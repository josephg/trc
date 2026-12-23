#[cfg_attr(target_arch = "aarch64", target_feature(enable = "neon"))] #[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse2"))] fn f() {} fn main() { f(); }
