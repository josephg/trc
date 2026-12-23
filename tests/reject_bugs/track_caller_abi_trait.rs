#![allow(warnings)] trait T { #[track_caller] extern "C" fn f(); #[track_caller] fn g(); } fn main() {}
