enum E { Bar, Baz } fn main() { match Some(E::Bar) { Some(Bar) => {} None => {} } }
