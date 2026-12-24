#![feature(rustc_attrs)] #[rustc_force_inline(why)] fn f() {} fn main() { f() }
