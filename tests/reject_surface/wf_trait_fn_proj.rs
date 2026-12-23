trait G { type V; } trait O { fn f(x: <Self as G>::V); } fn main() {}
