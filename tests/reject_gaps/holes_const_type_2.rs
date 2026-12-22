// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for constants
const C: (u8, _) = (3u8, 4u8);
