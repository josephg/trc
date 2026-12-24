#![feature(rustc_attrs)] #[cold] #[rustc_force_inline] fn f() {} fn main() { f() }
