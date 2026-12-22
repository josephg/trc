mod m { pub struct S; }
fn f(_s: ::m::S) {}
fn main() { f(m::S); }
