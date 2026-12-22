// E0425: a mistake in the argument of a macro that another file defines: the place is that of the argument
#[macro_use] mod m;
mod a;
fn main() { a::f(); }
