trait T { fn t(&self) {} } mod m { pub trait U { fn u(&self) {} } impl U for i32 {} } fn main() { { use m::U; 1i32.u(); } 1i32.u(); }
