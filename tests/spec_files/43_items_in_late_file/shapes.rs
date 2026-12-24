macro_rules! inner { ($n:ident) => { struct $n { w: u32, h: u32 } impl $n { fn new() -> $n { $n { w: 3, h: 4 } } } } }
macro_rules! outer { ($n:ident $m:ident) => { inner! { $n } trait Area { fn $m(&self) -> u32; } impl Area for $n { fn $m(&self) -> u32 { self.w * self.h } } $n::new().$m() } }
pub fn area(none: bool) -> u32 { if none { 0 } else { use std::fmt::Debug; let _: Option<&dyn Debug> = None; outer! { Rect get } } }
pub fn named() -> &'static str { macro_rules! name { ($n:ident) => { static $n: &str = stringify!($n); $n } } name! { HERE } }
