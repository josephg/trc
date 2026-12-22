// -: an inline module left open at the end of a.rs; what follows `mod a;` ends with a `}`
mod i { mod a; }
fn main() {}
