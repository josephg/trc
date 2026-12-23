#![allow(warnings)] struct S; impl S { #[track_caller] extern "C" fn f() {} } fn main() {}
