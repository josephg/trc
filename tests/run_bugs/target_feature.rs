// What there is if nobody asks: as in `rustc --print cfg`, but for x86-64-v3+, which is our default there (docs/design/targets.md).
fn main() {
    assert!(cfg!(target_feature = "sse2") == cfg!(target_arch = "x86_64"));
    assert!(!cfg!(target_feature = "avx512f"));
    assert!(cfg!(target_feature = "neon") == cfg!(target_arch = "aarch64"));
    assert!(cfg!(target_feature = "bulk-memory") == cfg!(target_arch = "wasm32"));
    assert!(cfg!(target_feature = "crt-static") == cfg!(target_os = "wasi"));
    assert!(!cfg!(target_feature = "ferris_wheel"));
    #[cfg(any(target_feature = "neon", target_feature = "sse2", target_feature = "sign-ext"))]
    fn known() -> i32 { 1 }
    assert!(known() == 1);
}
