// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for static variables
static C: &_ = &3u8;
