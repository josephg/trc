pub fn f() -> i32 { #![allow(unused)] match 1 { _ => 5 } }
impl S { #![allow(unused)] fn g() {} } struct S;
mod m { #![allow(unused)] }
mod n { #![cfg(off)] mod nowhere; }
mod n {}
fn h() { #![allow(unused)] }
extern "C" { #![allow(unused)] }