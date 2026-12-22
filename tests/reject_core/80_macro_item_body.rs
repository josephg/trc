macro_rules! m { ($n:ident) => { fn $n() { let x: i32 = true; } } } fn main() { m!(a); }
