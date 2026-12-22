mod a; mod b; mod c; mod d;
pub fn f() -> i64 { a::f() * 1000 + b::f() * 100 + c::f() * 10 + d::f() }
