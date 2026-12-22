trait T { unsafe fn f(); } struct S; impl T for S { fn f() {} } fn main() {}
