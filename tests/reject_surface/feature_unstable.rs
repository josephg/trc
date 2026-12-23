#[cfg_attr(target_arch = "aarch64", target_feature(enable = "sme"))] #[cfg_attr(target_arch = "x86_64", target_feature(enable = "avx10.1"))] fn f() {} fn main() { unsafe { f(); } }
