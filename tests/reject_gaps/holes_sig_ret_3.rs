// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for return types
fn f() -> (u8, _) { (3u8, 3u8) }
