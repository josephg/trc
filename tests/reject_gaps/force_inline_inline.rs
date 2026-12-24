#![feature(rustc_attrs)] #[rustc_force_inline] #[inline] fn f() {} fn main() { f() }
