#![feature(rustc_attrs)] #[rustc_force_inline] fn f() {} fn main() { let _: fn() = f; }
