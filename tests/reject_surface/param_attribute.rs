fn f(#[inline] a: u32) { let _ = a; } //~ ERROR allow, cfg, cfg_attr, deny, expect, forbid, and warn are the only allowed
fn main() { f(1) }
