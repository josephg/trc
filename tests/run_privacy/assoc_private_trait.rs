mod m { struct P; trait T { type A; } impl T for u8 { type A = P; } pub fn f() { let _x: <u8 as T>::A = P; } }
fn main() { m::f(); }
