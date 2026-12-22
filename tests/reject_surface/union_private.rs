mod m { pub union U { pub a: u8, b: u8 } pub fn f() -> U { U { b: 1 } } } fn main() { let _x = unsafe { m::f().b }; }
