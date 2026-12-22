mod m { enum E { A } }
fn f<T>(_t: T) {}
fn main() { f(|e| match e { m::E::A => {} }); }
