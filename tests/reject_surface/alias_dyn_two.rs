#![feature(trait_alias)]
trait O {} trait A = O; trait B = O; type T = dyn A + B; fn main() {}
