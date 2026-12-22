mod m { struct P; pub trait T { fn t(&self) {} } impl T for P {} pub fn g() -> impl T { P } } fn main() { m::g().t(); }
