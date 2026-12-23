#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] trait T { type O; fn f(); } struct S; impl T for S { type O = impl Copy; fn f() {} } fn main() { S::f(); }
