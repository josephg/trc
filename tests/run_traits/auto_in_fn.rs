#![feature(auto_traits, negative_impls)]
// Auto traits in a body, and what a negative impl says about a type of this crate.
struct No;
struct Holds(No);
impl !Copy for Holds {}
impl Clone for Holds { fn clone(&self) -> Self { println!("clone"); Holds(No) } }
fn main() {
    auto trait Inner {}
    unsafe auto trait Risky {}
    impl !Inner for No {}
    fn takes<T: Inner + Risky>(t: T) -> T { t }
    let auto = takes(3);
    println!("{} {}", auto, takes("a"));
    let _ = Holds(No).clone();
}
