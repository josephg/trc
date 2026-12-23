#[target_feature(enable = "warp9")] fn f() {} fn main() { unsafe { f(); } }
