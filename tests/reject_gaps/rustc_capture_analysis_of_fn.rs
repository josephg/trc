#![feature(rustc_attrs, stmt_expr_attributes)] #[rustc_capture_analysis] fn f() {} fn main() { f(); }
