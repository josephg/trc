trait T { fn f(); } struct S; impl T for S { unsafe fn f() {} } fn main() {}
