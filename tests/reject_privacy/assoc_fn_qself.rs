mod m { pub struct S; impl S { fn f() {} } }
fn main() { <m::S>::f(); }
