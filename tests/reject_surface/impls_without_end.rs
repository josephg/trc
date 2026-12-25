// Each `Vec` asks for the next, and nothing says what is in the last.
trait T {} impl<X> T for Vec<X> where Vec<Vec<X>>: T {} fn f<X>(_: Vec<X>) where Vec<X>: T {} fn main() { f(Vec::new()); }
