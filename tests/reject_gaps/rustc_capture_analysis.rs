#![feature(rustc_attrs, stmt_expr_attributes)] fn main() { let x = 1; let c = #[rustc_capture_analysis] move || x; c(); }
