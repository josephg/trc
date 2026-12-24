#![feature(rustc_attrs, stmt_expr_attributes)] #[rustc_dump_layout(size, align)] struct S { a: u8, b: u32 } fn main() {}
