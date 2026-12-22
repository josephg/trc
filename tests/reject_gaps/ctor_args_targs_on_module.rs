// rustc: error[E0109]: type arguments are not allowed on module `m`
mod m { pub fn f() -> u8 { 3 } } fn main() { m::<u8>::f(); }
