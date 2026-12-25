// E0716
// The value that `break` takes along borrows from one that ends there.
struct G(String);
impl Drop for G { fn drop(&mut self) {} }
impl G { fn get(&self) -> &str { &self.0 } }
fn main() {
    let s = loop { break G(String::from("a")).get(); }; //~ ERROR
    println!("{s}");
}
