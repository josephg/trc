#![feature(rustc_attrs, stmt_expr_attributes)] #[rustc_dump_variances] struct S<T>(T); fn main() {}
