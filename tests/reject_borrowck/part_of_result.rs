// E0716
// The value that a call gives ends with its statement, also if nothing needs to be dropped then and no lifetime goes through the call.
struct P { n: u32 }
impl P { fn get(&self) -> &u32 { &self.n } }
fn mk(n: u32) -> P { P { n } }
fn main() {
    let r = mk(1).get(); //~ ERROR
    println!("{r}");
}
