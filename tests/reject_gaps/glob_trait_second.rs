mod a { pub trait T { fn x(&self) {} } impl T for u8 {} } mod b { pub trait T { fn y(&self) {} } impl T for u8 {} } fn main() { use a::*; use b::*; 1u8.y(); }
